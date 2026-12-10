package app.overpoke.capture

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.WindowManager
import android.widget.TextView
import app.overpoke.core.FrameResult
import app.overpoke.core.NativeCore
import app.overpoke.data.FactsStore
import app.overpoke.data.TransferWatch
import app.overpoke.data.optIntOrNull
import app.overpoke.data.optStringOrNull
import app.overpoke.data.PokemonStore
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Foreground service that receives screen frames from MediaProjection and passes them to the
 * Rust core. Strictly read-only: it never touches the game, it only looks at pixels the user
 * agreed to share.
 *
 * Battery notes:
 * - The VirtualDisplay only produces a frame when the screen content changes, so a static
 *   screen costs nothing.
 * - Frames are captured at half resolution and analysed at most every [minIntervalMs];
 *   the interval stretches towards [IDLE_INTERVAL_MS] while nothing changes.
 * - Analysis runs on one background thread, with zero copies of the pixel buffer.
 */
class CaptureService : Service() {

    private lateinit var thread: HandlerThread
    private lateinit var worker: Handler
    private val main = Handler(Looper.getMainLooper())

    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var reader: ImageReader? = null
    private var bubble: TextView? = null

    private var lastAnalysis = 0L
    private var minIntervalMs = ACTIVE_INTERVAL_MS
    private var lastLabel: String? = null
    private var lastUnknownSave = 0L
    private var lastAudit = 0L
    private var lastAuditLabel: String? = null
    /** When a Team GO Rocket battle screen was last seen: the next encounter is a shadow catch. */
    private var lastRocketSeen = 0L
    /** When a Rocket intro (VS screen, leader) was last seen: the battle after it is against shadows. */
    private var lastRocketIntro = 0L
    private val battle by lazy { BattleLive(this) }
    /** Gym battles and raid lobbies: counters from storage (raid damage model). */
    private val gym by lazy { GymLive(this) }
    private var lastGymScan = 0L
    /** When the classifier last saw a gym: unknown frames soon after may be a raid or gym lobby. */
    private var lastGymLabel = 0L
    /** When it last saw the map: a gym or raid is opened from there. */
    private var lastMapLabel = 0L
    private var lastBattleScan = 0L
    /**
     * When the text of a battle screen was last read. Battle frames often look like an encounter
     * to the thumbnail classifier (same grass and sky), so the text decides: while this is recent,
     * encounter-looking frames are read as battle frames.
     */
    private var lastBattleText = 0L
    /** When a screen just before a battle (Rocket VS, party select) was last seen. */
    private var lastBattleStart = 0L
    private var bubbleParams: WindowManager.LayoutParams? = null
    @Volatile private var bubbleInBattle = false
    private var auditSaves = 0

    // Detail-page scanning: scan once each time a detail page settles (new Pokémon, swipe, power-up).
    private val ocr = Ocr()
    private var scanPendingSince = 0L
    private var lastScan = 0L
    private var lastCopied: String? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ActivityLog.file = java.io.File(getExternalFilesDir(null), "activity.log")
        thread = HandlerThread("overpoke-frames").apply { start() }
        worker = Handler(thread.looper)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopSelf()
            return START_NOT_STICKY
        }
        // Android 14+: must be in the foreground with type mediaProjection *before*
        // calling getMediaProjection().
        startForeground(NOTIFICATION_ID, buildNotification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)

        val resultCode = intent?.getIntExtra(EXTRA_RESULT_CODE, 0) ?: 0
        val data: Intent? = intent?.getParcelableExtra(EXTRA_DATA, Intent::class.java)
        if (resultCode == 0 || data == null || projection != null) return START_NOT_STICKY

        val mpm = getSystemService(MediaProjectionManager::class.java)
        val mp = mpm.getMediaProjection(resultCode, data) ?: run { stopSelf(); return START_NOT_STICKY }
        mp.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() = main.post { stopSelf() }.let { }
        }, main)
        projection = mp
        startCapture(mp)
        showBubble()
        return START_NOT_STICKY
    }

    private fun startCapture(mp: MediaProjection) {
        val metrics = resources.displayMetrics
        // 2/3 resolution: small HP / stardust text stays readable for OCR (~22 px tall) while
        // using ~45% of the memory bandwidth of full resolution.
        val w = metrics.widthPixels * 2 / 3
        val h = metrics.heightPixels * 2 / 3
        val r = ImageReader.newInstance(w, h, PixelFormat.RGBA_8888, 2)
        r.setOnImageAvailableListener({ onFrame(it) }, worker)
        reader = r
        display = mp.createVirtualDisplay(
            "overpoke", w, h, metrics.densityDpi * 2 / 3,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, r.surface, null, worker,
        )
    }

    private var exitFrames = 0

    private fun onFrame(r: ImageReader) {
        // A bug in one frame's handling must never stop screen reading for the rest of the session.
        try { handleFrame(r) } catch (e: Exception) {
            android.util.Log.e("OverPoke", "frame failed", e)
            ActivityLog.add("⚠ frame failed: ${e.javaClass.simpleName} ${e.message?.take(80) ?: ""}")
        }
    }

    private fun handleFrame(r: ImageReader) {
        val image = r.acquireLatestImage() ?: return
        image.use {
            if (ownScreenVisible) return
            val now = SystemClock.uptimeMillis()
            if (now - lastAnalysis < minIntervalMs) return
            lastAnalysis = now
            val plane = it.planes[0]
            val res = FrameResult.of(
                NativeCore.analyzeFrame(plane.buffer, it.width, it.height, plane.rowStride, plane.pixelStride),
            )
            if (!res.valid) return
            // Adaptive rate: react quickly while things move, back off when static.
            minIntervalMs = if (res.changed) ACTIVE_INTERVAL_MS
            else (minIntervalMs * 2).coerceAtMost(IDLE_INTERVAL_MS)

            // Learning mode: keep one picture of each stable screen OverPoke doesn't recognise yet,
            // so it can be labelled and added to the classifier later.
            if (!res.known && !res.changed && now - lastUnknownSave > UNKNOWN_SAVE_GAP_MS &&
                Prefs.saveUnknown(this) && NativeCore.claimUnknownSave()
            ) {
                lastUnknownSave = now
                saveFrame(it, res, UnknownFrames.dir(this), "unknown")
            }

            // Audit mode: one picture every 2 s, named with the label OverPoke assigned, so the
            // classifier can be checked against what was really on screen.
            val guessChanged = res.labelName != lastAuditLabel
            if ((now - lastAudit >= AUDIT_INTERVAL_MS || (guessChanged && now - lastAudit >= 300)) && Prefs.audit(this)) {
                lastAuditLabel = res.labelName
                lastAudit = now
                saveFrame(it, res, AuditFrames.dir(this), "audit")
                if (++auditSaves % 50 == 0) AuditFrames.trim(this)
            }

            val label = res.labelName
            if (label in ROCKET_LABELS) lastRocketSeen = now
            // Gym battles and raid lobbies, recognised by their text. The arena and VS screens have
            // their own labels now; a few arena frames may still pass for encounters or the map.
            if (res.known && label in GYM_LABELS) lastGymLabel = now
            if (res.known && label == "map") lastMapLabel = now
            val gymOn = Prefs.battleOverlay(this)
            if (gymOn && now - lastGymScan > GYM_SCAN_MS && (gym.active(now) || mayBeGymOrRaid(res, label, now))) {
                lastGymScan = now
                scanGym(it, now)
            }
            val gymActive = gymOn && gym.active(now)
            if (res.known && label in BATTLE_START_LABELS) {
                battle.reset()
                lastBattleStart = now
                if (label != "party_select") lastRocketIntro = now
            }
            // Live matchups: read the battle screen every ~1.5 s while a battle is on.
            val battleLikely = now - lastBattleText < BATTLE_TEXT_MS || now - lastBattleStart < BATTLE_START_MS
            // Mid-battle frames (charged-attack animation, shield prompt, swap menu) get many labels;
            // while battle text was read recently only a clear exit screen ends battle mode.
            // One exit-looking frame is not enough: a charged-attack flash can look like the map.
            exitFrames = if (res.known && label in BATTLE_EXIT_LABELS) exitFrames + 1 else 0
            val battleSticky = now - lastBattleText < BATTLE_STICKY_MS && exitFrames < 2
            val inBattle = Prefs.battleOverlay(this) && res.known && !gymActive &&
                (label in BATTLE_LABELS || battleSticky || (label in BATTLE_LOOKALIKES && battleLikely))
            if (inBattle && now - lastBattleScan > BATTLE_SCAN_MS) {
                lastBattleScan = now
                scanBattle(it, now, label)
            }
            // Window changes must happen on the main thread (doing it here crashed mid-battle).
            if (res.known && !inBattle && !gymActive && bubbleInBattle) main.post { placeBubble(false) }
            // Forget the current Pokémon only when really leaving its page (a mislabelled frame of
            // the same page, e.g. "egg_detail", must not wipe it), or after 5 minutes.
            if (res.known && TransferWatch.waiting()) {
                if (label == "map" || label == "main_menu") app.overpoke.data.Db.get(this).writableDatabase.let { TransferWatch.onDone(it, System.currentTimeMillis()) }
                if (label == DETAIL) TransferWatch.onDetailPage()
            }
            if (res.known && label in LEAVE_LABELS) current = null
            current?.let { if (SystemClock.uptimeMillis() - it.at > 5 * 60_000) current = null }
            // Screens worth reading: scan once each time one settles (new Pokémon, swipe,
            // scroll, power-up…), never per frame.
            if (label in SCAN_LABELS && !inBattle && !gymActive) {
                if (label != lastLabel || res.changed) {
                    if (scanPendingSince == 0L) scanPendingSince = now
                }
                // Pokémon pages: shorter waits, so the name is copied sooner (the appraisal bars are
                // guarded against mid-animation reads in scanDetail instead).
                val pokemonPage = label == DETAIL || label == APPRAISAL
                // Dialogs (a transfer confirmation) are often tapped away within a second: read at once.
                val quick = label in QUICK_LABELS
                val settle = if (quick) 0L else if (pokemonPage) SETTLE_POKEMON_MS else SETTLE_MS
                val gap = if (quick) MIN_SCAN_GAP_DIALOG_MS else if (pokemonPage) MIN_SCAN_GAP_POKEMON_MS else MIN_SCAN_GAP_MS
                if (scanPendingSince != 0L && (!res.changed || now - scanPendingSince > settle) && now - lastScan > gap) {
                    scanPendingSince = 0L
                    lastScan = now
                    when (label) {
                        DETAIL, APPRAISAL -> scanDetail(it, stable = !res.changed)
                        ENCOUNTER -> scanEncounter(it, now)
                        else -> scanTracker(it, label)
                    }
                }
            } else scanPendingSince = 0L

            if (label != lastLabel) {
                lastLabel = label
                if (label !in SCAN_LABELS && !inBattle && !gymActive) main.post { bubble?.text = "● $label" }
            }
        }
    }

    /** Copy an ImageReader frame into a Bitmap (dropping row padding). Caller recycles. */
    private fun toBitmap(image: android.media.Image): Bitmap {
        val plane = image.planes[0]
        val buf = plane.buffer.apply { rewind() }
        val padded = Bitmap.createBitmap(plane.rowStride / plane.pixelStride, image.height, Bitmap.Config.ARGB_8888)
        padded.copyPixelsFromBuffer(buf)
        if (padded.width == image.width) return padded
        return Bitmap.createBitmap(padded, 0, 0, image.width, image.height).also { padded.recycle() }
    }

    /** Appraisal bars from the last read taken while the screen was still moving. */
    private var unconfirmedBars: String? = null
    private var rejectedBarReads = 0

    private fun scanDetail(image: android.media.Image, stable: Boolean = true) {
        main.post { bubble?.text = "● reading…" }
        val bmp = toBitmap(image)
        val summary = try {
            val plane = image.planes[0]
            val lines = ocr.read(bmp)
            // The text can overrule the classifier: a friend whose buddy is a big legendary looks
            // like a Pokémon page in the thumbnail, but only a friend's page says "FRIENDSHIP LEVEL".
            val other = NativeCore.contentLabel(lines)
            val json = if (other.isNotEmpty()) "" else NativeCore.scanScreen(lines, plane.buffer, image.width, image.height, plane.rowStride, plane.pixelStride, current?.speciesId ?: "")
            if (other.isNotEmpty()) trackerSummary(image, bmp, other, lines)
            // Defending a gym: the page shows the gym panel and the nickname can't be changed now.
            // Its CP there is what's left after time in the gym, not its own: never saved. The
            // appraisal intro dims the panel ("This Rampardos was caught…" reads like a normal
            // page), but the gym stats are still there.
            else if (lines.contains("GO TO GYM") || lines.contains("TIME DEFENDED")) gymDefenderSummary(lines)
            // Blanche/Candela/Spark's appraisal intro covers the page for a moment.
            else if (json == "null" && lines.contains("available to analyze")) "● appraising…"
            else if (json == "null") scrolledSummary(lines)
            else if (barsStillFilling(json)) "● appraising…"
            else {
                // A page still settling (fading in) is no proof a pattern icon is new.
                val saved = PokemonStore.save(this, org.json.JSONObject(json).put("stable", stable))
                if (saved.rowId >= 0) current = Current(saved.rowId, saved.speciesId, saved.speciesName, saved.summary, SystemClock.uptimeMillis())
                val name = saved.suggestion
                when {
                    name == null -> "● ${saved.summary}  ✓ saved"
                    saved.alreadyNamed -> "● ${saved.summary}  ✓ named"
                    Prefs.copyNames(this) -> {
                        // Only the clipboard: the user pastes the name themselves (rules: no input).
                        if (name != lastCopied) {
                            val ok = copyToClipboard(name)
                            notifyName(name, saved.purposeName ?: "")
                            ActivityLog.add(if (ok) "✂ copied $name (${saved.purposeName})" else "✂ copy blocked, use the notification: $name")
                        }
                        lastCopied = name
                        "● ${saved.summary}\n✂ $name (${saved.purposeName}): paste as nickname"
                    }
                    else -> "● ${saved.summary}  ✓ saved · name $name"
                }
            }
        } catch (e: Exception) {
            android.util.Log.w("OverPoke", "detail scan failed", e)
            "● scan failed"
        } finally {
            bmp.recycle()
        }
        // A real nickname dialog says nothing worth logging (it's read only in case it's a transfer).
        // The bubble keeps its "paste as nickname" hint, which the user is reading right now.
        if (summary == "● nickname_dialog") return
        ActivityLog.add(summary.removePrefix("● ").replace("\n", " · "))
        main.post { bubble?.text = summary }
    }

    /**
     * The appraisal bars fill up together as an animation, so a read taken mid-way shows three
     * equal bars ([4,4,4], [11,11,11]). Those (and any read when the CP is covered) only count once
     * the next read agrees. Bars that don't fit the Pokémon's CP and HP are rejected by the IV
     * solver and read again; anything else counts at once. Waiting for a still
     * screen instead failed on lucky Pokémon (the sparkles never stop) and quick taps.
     */
    private fun barsStillFilling(json: String): Boolean {
        val obj = org.json.JSONObject(json)
        if (obj.optBoolean("barsRejected") && rejectedBarReads < MAX_REJECTED_BAR_READS) {
            rejectedBarReads++
            scanPendingSince = SystemClock.uptimeMillis()
            return true
        }
        rejectedBarReads = 0
        val arr = obj.optJSONArray("appraisal") ?: run { unconfirmedBars = null; return false }
        val bars = arr.toString()
        val allEqual = arr.length() == 3 && arr.getInt(0) == arr.getInt(1) && arr.getInt(1) == arr.getInt(2)
        // Without the CP (covered by a big Pokémon) there's no CP check to reject half-filled
        // bars, so every read waits for the next one to agree.
        val needsTwo = allEqual || obj.isNull("cp")
        if (!needsTwo || bars == unconfirmedBars) { unconfirmedBars = null; return false }
        unconfirmedBars = bars
        scanPendingSince = SystemClock.uptimeMillis()  // read again right away
        return true
    }

    private fun gymDefenderSummary(lines: String): String {
        val oid = org.json.JSONArray(NativeCore.findNames(lines)).let { a -> if (a.length() > 0) a.getJSONObject(0).optInt("oid", -1).takeIf { it >= 0 } else null }
        // The nickname: the large line right under the Pokémon, above the gym name.
        val nick = lines.lineSequence().mapNotNull { l ->
            val box = l.substringBefore('\t').split(' ').mapNotNull { it.toFloatOrNull() }
            if (box.size == 4 && box[1] > 0.3 && box[1] < 0.5 && (box[0] + box[2]) / 2 in 0.35f..0.65f) l.substringAfter('\t') else null
        }.firstOrNull()
        val hit = PokemonStore.markInGym(this, oid, current?.rowId, nick)
        return if (hit == null) "● in a gym: rename it when it's back"
        else "● 🛡 ${hit.second} is in a gym: rename it when it's back".also {
            current = Current(hit.first, "", hit.second, it.removePrefix("● "), SystemClock.uptimeMillis())
        }
    }

    /** Returns false if Android refused (some versions limit background clipboard access). */
    /**
     * Short-term memory: the Pokémon whose detail page is open. When the page is scrolled down
     * (CP/HP/name off screen), what's still visible is attached to this Pokémon, as long as
     * nothing on screen contradicts it (candy, types, moves) and we never left its detail page.
     */
    private data class Current(val rowId: Long, val speciesId: String, val speciesName: String, val summary: String, val at: Long)
    @Volatile private var current: Current? = null

    /**
     * Nothing identifiable on this frame. Usually a transition (page fading, swipe in progress):
     * keep showing the Pokémon recognised moments ago instead of a scary "couldn't read".
     */
    private fun stillShowing(): String {
        val c = current
        return if (c != null && SystemClock.uptimeMillis() - c.at < 15_000) "● ${c.summary}" else "● couldn't read this Pokémon"
    }

    private fun speciesName(id: String) =
        runCatching { org.json.JSONObject(NativeCore.speciesDetail(id)).getString("name") }.getOrDefault(id)

    private fun remember(rowId: Long, speciesId: String, how: String) {
        val name = speciesName(speciesId)
        PokemonStore.touch(this, rowId)
        current = Current(rowId, speciesId, name, "$name  ✓ $how", SystemClock.uptimeMillis())
    }

    /**
     * The page couldn't be read in full (scrolled, or a number misread). Identify the Pokémon by,
     * in order: an OverPoke name anywhere on screen, the remembered Pokémon, or candy + exact
     * weight/height matching one saved Pokémon. Then save what's visible (moves, catch info).
     */
    private fun scrolledSummary(lines: String): String {
        val names = org.json.JSONArray(NativeCore.findNames(lines))
        if (names.length() > 0) {
            val oid = names.getJSONObject(0).getInt("oid")
            PokemonStore.findByOid(this, oid)?.let { (rowId, sp) -> remember(rowId, sp, "named") }
                ?: ActivityLog.add("name with ID $oid on screen, but no saved Pokémon has that ID")
        }
        var c = current
        var s: org.json.JSONObject? = c?.let { NativeCore.scanScrolled(lines, it.speciesId) }
            ?.takeIf { it != "null" }?.let { org.json.JSONObject(it) }
        if (c == null || s == null || !s.getBoolean("consistent")) {
            val p = org.json.JSONObject(NativeCore.identifyPartial(lines))
            val sp = p.getJSONArray("species").let { a -> List(a.length()) { a.getString(it) } }
            val w = if (p.isNull("weight")) null else p.getString("weight")
            val h = if (p.isNull("height")) null else p.getString("height")
            val found = if (w != null && h != null) PokemonStore.findByFingerprint(this, sp, w, h) else null
            if (found == null) return stillShowing()
            remember(found.first, found.second, "recognised")
            c = current!!
            s = org.json.JSONObject(NativeCore.scanScrolled(lines, c.speciesId).takeIf { it != "null" } ?: return "● ${c.summary}")
            if (!s.getBoolean("consistent")) return stillShowing()
        }
        val cur = c ?: return stillShowing()
        val sc = s ?: return "● ${cur.summary}"
        val parts = buildList {
            if (sc.getJSONArray("moves").length() > 0) add("moves")
            if (!sc.isNull("caughtPlace") || !sc.isNull("caughtDate")) add("catch info")
        }
        if (parts.isEmpty()) return "● ${cur.summary}"
        PokemonStore.saveScrolled(this, cur.rowId, sc)
        return "● ${cur.summary}  ✓ ${parts.joinToString(" + ")} saved"
    }

    private fun copyToClipboard(text: String): Boolean = try {
        val cm = getSystemService(android.content.ClipboardManager::class.java)
        cm.setPrimaryClip(android.content.ClipData.newPlainText("OverPoke nickname", text))
        cm.primaryClip?.getItemAt(0)?.text?.toString().let { it == null || it == text }
    } catch (e: Exception) {
        android.util.Log.w("OverPoke", "clipboard copy failed", e)
        false
    }

    /** "Nickname ready" notification: tapping it copies the name via [app.overpoke.CopyActivity]. */
    private fun notifyName(name: String, purpose: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(NAMES_CHANNEL, "Nickname suggestions", NotificationManager.IMPORTANCE_DEFAULT))
        val tap = PendingIntent.getActivity(
            this, name.hashCode(),
            Intent(this, app.overpoke.CopyActivity::class.java).putExtra(app.overpoke.CopyActivity.EXTRA_TEXT, name)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        nm.notify(
            NAME_NOTIFICATION_ID,
            Notification.Builder(this, NAMES_CHANNEL)
                .setSmallIcon(android.R.drawable.ic_menu_edit)
                .setContentTitle("Nickname ready: $name")
                .setContentText("$purpose · tap to copy, then paste it as the nickname")
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build(),
        )
    }

    private fun scanEncounter(image: android.media.Image, now: Long, read: String? = null) {
        val bmp = toBitmap(image)
        val source = if (now - lastRocketSeen < ROCKET_WINDOW_MS) "shadow" else "wild"
        val summary = try {
            val text = read ?: ocr.read(bmp)
            // A battle screen the classifier took for an encounter: hand it to the battle overlay.
            if (Prefs.battleOverlay(this) && battle.isBattle(text)) {
                lastBattleText = now
                lastBattleScan = now
                showBattle(battle.onFrame(text, now, rocket = now - lastRocketIntro < ROCKET_WINDOW_MS))
                return
            }
            val other = NativeCore.contentLabel(text)
            val json = if (other.isNotEmpty()) "" else NativeCore.scanEncounter(text, source, Prefs.boostedTypes(this))
            if (other.isNotEmpty()) trackerSummary(image, bmp, other, text)
            else if (json == "null") "● encounter" else {
                val e = org.json.JSONObject(json)
                val lv = if (e.getDouble("minLevel") == e.getDouble("maxLevel")) "L%.0f".format(e.getDouble("minLevel"))
                else "L%.0f–%.0f".format(e.getDouble("minLevel"), e.getDouble("maxLevel"))
                val weather = when { e.isNull("boosted") -> ""; e.getBoolean("boosted") -> " ☀boosted"; else -> "" }
                val hundo = if (e.getBoolean("hundoPossible")) " · 💯 possible" else ""
                "● %s %s · %s%s · %.0f–%.0f%% · %s%s".format(
                    e.getString("speciesName"), "CP${e.getInt("cp")}", e.getString("source"), weather,
                    e.getDouble("minPercent"), e.getDouble("maxPercent"), lv, hundo,
                )
            }
        } catch (e: Exception) {
            android.util.Log.w("OverPoke", "encounter scan failed", e)
            "● encounter"
        } finally {
            bmp.recycle()
        }
        // A real nickname dialog says nothing worth logging (it's read only in case it's a transfer).
        // The bubble keeps its "paste as nickname" hint, which the user is reading right now.
        if (summary == "● nickname_dialog") return
        ActivityLog.add(summary.removePrefix("● ").replace("\n", " · "))
        main.post { bubble?.text = summary }
    }

    private fun scanBattle(image: android.media.Image, now: Long, label: String?) {
        val bmp = toBitmap(image)
        var notBattle: String? = null
        val text = try {
            val lines = ocr.read(bmp)
            if (battle.isBattle(lines)) {
                lastBattleText = now
                battle.onFrame(lines, now, rocket = now - lastRocketIntro < ROCKET_WINDOW_MS)
            } else {
                notBattle = lines
                null
            }
        } catch (e: Exception) {
            android.util.Log.w("OverPoke", "battle scan failed", e)
            null
        } finally {
            bmp.recycle()
        }
        showBattle(text)
        // Taken for a battle only because one was about to start: a real encounter still gets read.
        if (notBattle != null && label == ENCOUNTER && now - lastBattleText >= BATTLE_TEXT_MS) scanEncounter(image, now, notBattle)
    }

    /**
     * Frames worth reading for a gym or raid lobby when none is going on yet: the screens around
     * a gym (its lobby is often taken for the weather screen or the party picker), and screens
     * the classifier doesn't know shortly after a gym or the map (never other apps' screens).
     */
    private fun mayBeGymOrRaid(res: FrameResult, label: String?, now: Long): Boolean =
        if (res.known) label in GYM_PROBE_LABELS
        else now - lastGymLabel < GYM_HINT_MS || now - lastMapLabel < MAP_HINT_MS

    private var lastGymLog: String? = null

    private fun scanGym(image: android.media.Image, now: Long) {
        val bmp = toBitmap(image)
        val text = try {
            val lines = ocr.read(bmp)
            // "Choose your party" (also a gym probe screen): remember the team for the battle overlay.
            if (battle.onPartyScreen(lines, now)) null else gym.onFrame(lines, now)
        } catch (e: Exception) {
            android.util.Log.w("OverPoke", "gym scan failed", e)
            null
        } finally {
            bmp.recycle()
        }
        text ?: return
        if (text != lastGymLog) {
            lastGymLog = text
            ActivityLog.add("gym · " + text.replace("\n", " · "))
        }
        // Window changes must happen on the main thread.
        main.post { placeBubble(true); bubble?.text = text }
        gym.newCounters?.let { c ->
            gym.newCounters = null
            val ok = copyToClipboard(c.search)
            notifyCopy("${c.title}: ${c.names.joinToString(", ")}", "Tap to copy the search: ${c.search}", c.search)
            ActivityLog.add("${c.title}: ${c.names.joinToString(", ")} · ${if (ok) "✂ copied" else "tap notification to copy"} ${c.search}")
        }
    }

    private var lastBattleLog: String? = null

    private fun showBattle(text: String?) {
        text ?: return
        if (text != lastBattleLog) {
            lastBattleLog = text
            ActivityLog.add("battle · " + text.replace("\n", " · "))
        }
        main.post { placeBubble(true); bubble?.text = text }
        battle.newCounters?.let { c ->
            battle.newCounters = null
            val ok = copyToClipboard(c.search)
            notifyCopy("Best vs ${c.enemy}: ${c.names.joinToString(", ")}", "Tap to copy the search: ${c.search}", c.search)
            ActivityLog.add("rocket · best vs ${c.enemy}: ${c.names.joinToString(", ")} · ${if (ok) "✂ copied" else "tap notification to copy"} ${c.search}")
        }
    }

    /** A notification whose tap copies [copy] (CopyActivity); the user pastes it themselves. */
    private fun notifyCopy(title: String, text: String, copy: String) {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(NAMES_CHANNEL, "Nickname suggestions", NotificationManager.IMPORTANCE_DEFAULT))
        val tap = PendingIntent.getActivity(
            this, copy.hashCode(),
            Intent(this, app.overpoke.CopyActivity::class.java).putExtra(app.overpoke.CopyActivity.EXTRA_TEXT, copy)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        nm.notify(
            COUNTERS_NOTIFICATION_ID,
            Notification.Builder(this, NAMES_CHANNEL)
                .setSmallIcon(android.R.drawable.ic_menu_search)
                .setContentTitle(title).setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setContentIntent(tap).setAutoCancel(true)
                .build(),
        )
    }

    /** In battle the bubble moves left, below the top bar, so it hides neither side's name/CP. */
    private fun placeBubble(inBattle: Boolean) {
        val tv = bubble ?: return
        val lp = bubbleParams ?: return
        if (bubbleInBattle == inBattle) return
        bubbleInBattle = inBattle
        val h = resources.displayMetrics.heightPixels
        if (inBattle) {
            lp.gravity = Gravity.TOP or Gravity.START
            lp.y = (h * 0.15).toInt()
        } else {
            lp.gravity = Gravity.TOP or Gravity.END
            lp.y = 140
        }
        getSystemService(WindowManager::class.java).updateViewLayout(tv, lp)
    }

    private fun scanTracker(image: android.media.Image, guessed: String) {
        val bmp = toBitmap(image)
        val summary = try {
            val text = ocr.read(bmp)
            typeHintSummary(text) ?: trackerSummary(image, bmp, NativeCore.contentLabel(text).ifEmpty { guessed }, text)
        } catch (e: Exception) {
            android.util.Log.w("OverPoke", "tracker scan failed", e)
            "● $guessed"
        } finally {
            bmp.recycle()
        }
        // A real nickname dialog says nothing worth logging (it's read only in case it's a transfer).
        // The bubble keeps its "paste as nickname" hint, which the user is reading right now.
        if (summary == "● nickname_dialog") return
        ActivityLog.add(summary.removePrefix("● ").replace("\n", " · "))
        main.post { bubble?.text = summary }
    }

    private var lastTypeHint: String? = null
    private var lastTypeHintAt = 0L

    /**
     * A Team GO Rocket grunt's "Type Effectiveness" hint (tapping the grunt's type on the party
     * screen): the best three stored attackers against that type, copied as a CP search.
     */
    private fun typeHintSummary(text: String): String? {
        if (!Prefs.battleOverlay(this)) return null
        val type = NativeCore.typeHint(text).ifEmpty { return null }
        val now = SystemClock.uptimeMillis()
        val repeat = type == lastTypeHint && now - lastTypeHintAt < 60_000
        lastTypeHint = type
        lastTypeHintAt = now
        val c = battle.typeCounters(type) ?: return "● ${type.replaceFirstChar { it.uppercase() }}-type grunt (no counters in OverPoke yet)"
        if (!repeat) {
            val ok = copyToClipboard(c.search)
            notifyCopy("Best vs ${c.enemy}: ${c.names.joinToString(", ")}", "Tap to copy the search: ${c.search}", c.search)
            ActivityLog.add("rocket · best vs ${c.enemy}: ${c.names.joinToString(", ")} · ${if (ok) "✂ copied" else "tap notification to copy"} ${c.search}")
        }
        return "● vs ${c.enemy}: ${c.names.joinToString(", ")}\n✂ ${c.search}: paste in storage search"
    }

    private fun org.json.JSONArray.toListOfObjects() = (0 until length()).map { getJSONObject(it) }

    /** Reads and saves a tracker screen from text already read off `bmp`. Returns the bubble text. */
    private fun trackerSummary(image: android.media.Image, bmp: Bitmap, label: String, text: String): String {
            if (label == "trade_wait") app.overpoke.data.TradeWatch.onTradeScreen(app.overpoke.data.Db.get(this).writableDatabase, text, System.currentTimeMillis())
            val facts = org.json.JSONArray(NativeCore.scanFacts(label, text))
            if (label == "friend_profile") FriendLevel.fill(ocr, bmp, text, facts)
            val plane = image.planes[0]
            Transfers.enrich(facts, text, plane.buffer, image.width, image.height, plane.rowStride, plane.pixelStride, current?.rowId)
            // Gym badge tier is the frame colour: read from this frame's pixels.
            if (label == "gym_detail" && facts.length() > 0) {
                val plane = image.planes[0]
                val tier = NativeCore.gymTier(text, plane.buffer, image.width, image.height, plane.rowStride, plane.pixelStride)
                for (i in 0 until facts.length()) facts.getJSONObject(i).takeIf { it.getString("kind") == "gymBadge" }?.put("tier", tier)
            }
            // Remember the weather's boosted types for encounter estimates.
            for (i in 0 until facts.length()) {
                val f = facts.getJSONObject(i)
                if (f.getString("kind") == "weather") {
                    val types = f.getJSONArray("boosted")
                    Prefs.setBoostedTypes(this, List(types.length()) { types.getString(it) }.joinToString(","))
                }
            }
            val n = FactsStore.save(this, facts)
            return if (n == 0) "● $label" else "● $label  ✓ $n saved"
    }


    private fun saveFrame(image: android.media.Image, res: FrameResult, dir: java.io.File, prefix: String) {
        val bmp = toBitmap(image)
        val name = "%s_%s_%s_near-%s_d%d.jpg".format(
            prefix, SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date()), res.labelName, res.nearestName, res.distance,
        )
        java.io.File(dir, name).outputStream().use { bmp.compress(Bitmap.CompressFormat.JPEG, 85, it) }
        bmp.recycle()
    }

    private fun showBubble() {
        val wm = getSystemService(WindowManager::class.java)
        val tv = TextView(this).apply {
            text = "● starting…"
            setTextColor(Color.WHITE)
            textSize = 11f
            setPadding(24, 10, 24, 10)
            background = GradientDrawable().apply {
                cornerRadius = 40f
                setColor(Color.argb(170, 20, 20, 30))
            }
        }
        val lp = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            // Never steals focus or touches: the game behaves exactly as without OverPoke.
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.END
            x = 24
            y = 140
        }
        wm.addView(tv, lp)
        bubble = tv
        bubbleParams = lp
    }

    private fun buildNotification(): Notification {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL, "Screen reading", NotificationManager.IMPORTANCE_LOW),
        )
        val stop = PendingIntent.getService(
            this, 0, Intent(this, CaptureService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_menu_view)
            .setContentTitle("OverPoke is reading the screen")
            .setContentText("Read-only. Tap Stop to end.")
            .addAction(Notification.Action.Builder(null, "Stop", stop).build())
            .setOngoing(true)
            .build()
    }

    override fun onDestroy() {
        bubble?.let { getSystemService(WindowManager::class.java).removeView(it) }
        bubble = null
        display?.release()
        reader?.close()
        projection?.stop()
        worker.post { ocr.close() }
        projection = null
        thread.quitSafely()
        super.onDestroy()
    }

    companion object {
        const val EXTRA_RESULT_CODE = "resultCode"
        const val EXTRA_DATA = "data"
        const val ACTION_STOP = "app.overpoke.STOP"
        private const val CHANNEL = "capture"
        private const val NOTIFICATION_ID = 1
        private const val NAME_NOTIFICATION_ID = 2
        private const val COUNTERS_NOTIFICATION_ID = 3
        private const val NAMES_CHANNEL = "names"
        private const val ACTIVE_INTERVAL_MS = 250L
        private const val IDLE_INTERVAL_MS = 800L
        private const val UNKNOWN_SAVE_GAP_MS = 5000L
        private const val AUDIT_INTERVAL_MS = 2000L
        /** Set by MainActivity while OverPoke's own screen is in front. */
        @Volatile var ownScreenVisible = false

        private const val DETAIL = "pokemon_detail"
        private const val APPRAISAL = "appraisal"
        private const val ENCOUNTER = "encounter"
        /** Screens that mean the user has left the Pokémon's detail page. */
        private val LEAVE_LABELS = setOf(
            "storage_grid", "storage_search", "tags", "map", "main_menu", "encounter", "encounter_items",
            "catch_throw", "catch_summary", "shop", "friends_list", "profile_me", "items", "eggs", "nearby_raids",
            "gym_battle",
        )
        private val GYM_LABELS = setOf("gym", "gym_vs", "gym_battle")
        private val ROCKET_LABELS = setOf("rocket_battle", "rocket_vs", "rocket_leader", "rocket_summary")
        private const val ROCKET_WINDOW_MS = 3 * 60 * 1000L
        /** Battle screens read for the live matchup overlay (trainer battles share Rocket's layout). */
        private val BATTLE_LABELS = setOf("rocket_battle", "pvp_battle")
        /** Screens just before a battle: the next battle is a new team. */
        private val BATTLE_START_LABELS = setOf("party_select", "rocket_vs", "rocket_leader")
        private const val BATTLE_SCAN_MS = 1500L
        /** Gym / raid screens are read at most this often. */
        private const val GYM_SCAN_MS = 1500L
        /** Known screens that may be a gym lobby, VS, "NEXT UP", the result or a raid screen. */
        private val GYM_PROBE_LABELS = setOf("gym", "gym_vs", "gym_battle", "party_pick", "party_select", "weather", "ar_camera", "dialog")
        /** Unknown screens this soon after a gym are read too (raid screens have no label yet). */
        private const val GYM_HINT_MS = 60_000L
        private const val MAP_HINT_MS = 15_000L
        /** Screens a battle frame is often mistaken for (same arena background). */
        private val BATTLE_LOOKALIKES = setOf("encounter", "catch_throw", "catch_wobble", "buddy", "ar_camera")
        /** Battle text this recent keeps look-alike frames in battle mode (the text can be hidden
         *  for a few seconds by a charged-attack animation or the shield prompt). */
        private const val BATTLE_TEXT_MS = 8000L
        /** Battle text this recent keeps the overlay up on any screen but an exit one. */
        private const val BATTLE_STICKY_MS = 15_000L
        /** Screens that mean the battle is really over. */
        private val BATTLE_EXIT_LABELS = setOf("map", "main_menu", "rocket_summary", "pvp_summary", DETAIL, "storage_grid")
        /** After a battle-start screen, arena frames are read as battle frames this long, so the
         *  first ranking shows without waiting for the encounter scan to settle. */
        private const val BATTLE_START_MS = 20_000L
        private const val SETTLE_MS = 600L
        private const val SETTLE_POKEMON_MS = 350L
        private const val MIN_SCAN_GAP_POKEMON_MS = 400L
        private const val MAX_REJECTED_BAR_READS = 5
        private const val MIN_SCAN_GAP_MS = 700L
        private val SCAN_LABELS = setOf(
            DETAIL, APPRAISAL, ENCOUNTER, "weather", "tags", "friends_list", "friend_profile", "gift_open", "items", "eggs",
            "egg_detail", "profile_me", "storage_grid", "storage_search", "tag_assign",
            "gym_detail", "gym_badges", "buddy_history", "dialog", "research_today", "battle_parties",
            // The transfer confirmation is often taken for the nickname dialog (same white card).
            "nickname_dialog",
            // Trades: the Pokémon offered leaves storage (TradeWatch).
            "trade_wait",
        )
        private val QUICK_LABELS = setOf("dialog", "nickname_dialog")
        private const val MIN_SCAN_GAP_DIALOG_MS = 300L

        fun start(ctx: Context, resultCode: Int, data: Intent) {
            ctx.startForegroundService(
                Intent(ctx, CaptureService::class.java)
                    .putExtra(EXTRA_RESULT_CODE, resultCode)
                    .putExtra(EXTRA_DATA, data),
            )
        }
    }
}
