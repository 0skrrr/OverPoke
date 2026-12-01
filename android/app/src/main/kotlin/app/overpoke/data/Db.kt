package app.overpoke.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper

/**
 * The local OverPoke database. Everything the trackers learn from the screen lands here, and
 * the viewer reads it back. It lives only on this phone: the app has no network permission, and
 * there is no export or sync of friends' data (docs/tos-compliance.md).
 *
 * Uses Android's built-in SQLite (no extra library, no APK cost).
 *
 * Conventions: timestamps are epoch milliseconds; `first_seen` / `last_seen` record when OverPoke
 * saw something; `gone_at` marks things that disappeared in a complete sweep (soft delete, undoable).
 */
class Db private constructor(ctx: Context) : SQLiteOpenHelper(ctx, "overpoke.db", null, VERSION) {

    override fun onConfigure(db: SQLiteDatabase) {
        db.setForeignKeyConstraintsEnabled(true)
        db.enableWriteAheadLogging()
    }

    override fun onCreate(db: SQLiteDatabase) {
        exec(db, SCHEMA_V1)
        onUpgrade(db, 1, VERSION)
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Step-by-step migrations. Never drop user data.
        if (oldVersion < 2) exec(db, MIGRATION_2)
        if (oldVersion < 3) exec(db, MIGRATION_3)
        if (oldVersion < 4) exec(db, MIGRATION_4)
        if (oldVersion < 5) exec(db, MIGRATION_5)
        if (oldVersion < 6) exec(db, MIGRATION_6)
        if (oldVersion < 7) exec(db, MIGRATION_7)
        if (oldVersion < 8) exec(db, MIGRATION_8)
        if (oldVersion < 9) exec(db, MIGRATION_9)
        if (oldVersion < 10) exec(db, MIGRATION_10)
        if (oldVersion < 11) exec(db, MIGRATION_11)
        if (oldVersion < 12) exec(db, MIGRATION_12)
        if (oldVersion < 13) exec(db, MIGRATION_13)
        if (oldVersion < 14) exec(db, MIGRATION_14)
        if (oldVersion < 15) exec(db, MIGRATION_15)
        if (oldVersion < 16) exec(db, MIGRATION_16)
    }

    private fun exec(db: SQLiteDatabase, sql: String) =
        sql.split(";").map { it.trim() }.filter { it.isNotEmpty() }.forEach(db::execSQL)

    /**
     * A consistent copy of the whole database in OverPoke's own folder on the phone
     * (Android/data/app.overpoke/files/export), for backups and for checking the data on a
     * computer. Nothing is sent anywhere.
     */
    fun exportCopy(ctx: Context): java.io.File {
        val dir = java.io.File(ctx.getExternalFilesDir(null), "export").apply { mkdirs() }
        val out = java.io.File(dir, "overpoke.db")
        // SQLite creates its files owner-only; build the copy privately, then copy it over as a
        // normal file (like the audit pictures) so it can be read over USB.
        val tmp = java.io.File(ctx.cacheDir, "export.db").apply { delete() }
        writableDatabase.execSQL("VACUUM INTO '" + tmp.absolutePath.replace("'", "''") + "'")
        out.delete()
        tmp.copyTo(out, overwrite = true)
        tmp.delete()
        return out
    }

    /** Row counts per tracker table, for the overview screen. */
    fun counts(): Map<String, Long> = readableDatabase.let { db ->
        TRACKED_TABLES.associateWith { t ->
            db.rawQuery("SELECT COUNT(*) FROM $t" + if (t in SOFT_DELETE) " WHERE gone_at IS NULL" else "", null)
                .use { c -> if (c.moveToFirst()) c.getLong(0) else 0L }
        }
    }

    companion object {
        private const val VERSION = 16

        /** v2: detail-page scans — fingerprint (weight/height) and IV ambiguity. */
        private val MIGRATION_2 = """
            ALTER TABLE pokemon ADD COLUMN weight TEXT;
            ALTER TABLE pokemon ADD COLUMN height TEXT;
            ALTER TABLE pokemon ADD COLUMN iv_candidates INTEGER;
            CREATE INDEX pokemon_fingerprint ON pokemon(species_id, weight, height)
        """.trimIndent()

        /** v3: IV percentage range while the exact IVs are still ambiguous. */
        private val MIGRATION_3 = """
            ALTER TABLE pokemon ADD COLUMN iv_min_pct REAL;
            ALTER TABLE pokemon ADD COLUMN iv_max_pct REAL
        """.trimIndent()

        /** v4: tracker screens — friend status, trainer stats. */
        private val MIGRATION_4 = """
            ALTER TABLE friend ADD COLUMN status TEXT;
            ALTER TABLE friend ADD COLUMN gift_waiting INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE friend ADD COLUMN xp INTEGER;
            CREATE TABLE trainer_stat (key TEXT PRIMARY KEY, value TEXT NOT NULL, at INTEGER NOT NULL)
        """.trimIndent()

        /** v5: OverPoke nicknames — the suggested name, and whether the user fixed the purpose. */
        private val MIGRATION_5 = """
            ALTER TABLE pokemon ADD COLUMN suggested_name TEXT;
            ALTER TABLE pokemon ADD COLUMN purpose_locked INTEGER NOT NULL DEFAULT 0
        """.trimIndent()

        /** v6: what the suggestion was built from, so it can be rebuilt when thresholds change. */
        private val MIGRATION_6 = """
            ALTER TABLE pokemon ADD COLUMN great_rank INTEGER;
            ALTER TABLE pokemon ADD COLUMN ultra_rank INTEGER;
            ALTER TABLE pokemon ADD COLUMN flags INTEGER
        """.trimIndent()

        /** v7: the user's tags in the game's order (for noticing deleted or renamed tags). */
        private val MIGRATION_7 = """
            CREATE TABLE tag_list (
                tag TEXT PRIMARY KEY,
                pos INTEGER,
                last_seen INTEGER
            )
        """.trimIndent()

        /** v8: the user's own profile was once read as a friend named "ME" (its tab label). */
        private val MIGRATION_8 = """
            DELETE FROM gift WHERE friend_id IN (SELECT id FROM friend WHERE trainer_name = 'ME');
            DELETE FROM friend WHERE trainer_name = 'ME';
            DELETE FROM trainer_stat WHERE key LIKE 'friend:ME:%'
        """.trimIndent()

        /** v9: gym badge page numbers and the Buddy History. */
        private val MIGRATION_9 = """
            ALTER TABLE gym_badge ADD COLUMN victories INTEGER;
            ALTER TABLE gym_badge ADD COLUMN time_defended TEXT;
            ALTER TABLE gym_badge ADD COLUMN treats INTEGER;
            ALTER TABLE gym_badge ADD COLUMN defending TEXT;
            ALTER TABLE gym_badge ADD COLUMN defending_at INTEGER;
            ALTER TABLE gym_badge ADD COLUMN truncated INTEGER NOT NULL DEFAULT 0;
            CREATE TABLE buddy_history (
                species TEXT PRIMARY KEY, species_id TEXT, days INTEGER, last_together TEXT,
                caught_date TEXT, caught_place TEXT, walk_km REAL, treats INTEGER, play INTEGER,
                battles INTEGER, snapshots INTEGER, new_places INTEGER, routes INTEGER,
                last_seen INTEGER NOT NULL
            )
        """.trimIndent()

        /**
         * v10: a frame caught mid-swipe could save one Pokémon twice (same species, CP and exact
         * IVs, a second OverPoke ID). Remove the newer copy, if it's from the last two days and was
         * never named in the game.
         */
        private val MIGRATION_10 = """
            CREATE TEMP TABLE dup AS
              SELECT b.id AS id FROM pokemon a JOIN pokemon b
                ON a.species_id = b.species_id AND a.cp = b.cp AND a.id < b.id
               AND a.iv_exact = 1 AND b.iv_exact = 1
               AND a.iv_atk = b.iv_atk AND a.iv_def = b.iv_def AND a.iv_sta = b.iv_sta
               AND a.gone_at IS NULL AND b.gone_at IS NULL
              WHERE b.first_seen > (strftime('%s','now') - 2 * 86400) * 1000
                AND (b.nickname IS NULL OR b.suggested_name IS NULL OR b.nickname != b.suggested_name);
            DELETE FROM pokemon_tag WHERE pokemon_id IN (SELECT id FROM dup);
            DELETE FROM pokemon_event WHERE pokemon_id IN (SELECT id FROM dup);
            DELETE FROM pokemon WHERE id IN (SELECT id FROM dup);
            DROP TABLE dup
        """.trimIndent()

        /** v11: the same for a sibling form read while the types were hidden (Wooper / Paldean Wooper). */
        private val MIGRATION_11 = """
            CREATE TEMP TABLE dup AS
              SELECT b.id AS id FROM pokemon a JOIN pokemon b
                ON a.species_id != b.species_id AND a.cp = b.cp AND a.id < b.id
               AND replace(replace(replace(replace(replace(replace(replace(a.species_id, '_alolan', ''), '_galarian', ''), '_hisuian', ''), '_paldean', ''), '_aqua', ''), '_blaze', ''), '_combat', '')
                 = replace(replace(replace(replace(replace(replace(replace(b.species_id, '_alolan', ''), '_galarian', ''), '_hisuian', ''), '_paldean', ''), '_aqua', ''), '_blaze', ''), '_combat', '')
               AND a.iv_exact = 1 AND b.iv_exact = 1
               AND a.iv_atk = b.iv_atk AND a.iv_def = b.iv_def AND a.iv_sta = b.iv_sta
               AND a.gone_at IS NULL AND b.gone_at IS NULL
              WHERE b.first_seen > (strftime('%s','now') - 2 * 86400) * 1000
                AND (b.nickname IS NULL OR b.suggested_name IS NULL OR b.nickname != b.suggested_name);
            DELETE FROM pokemon_tag WHERE pokemon_id IN (SELECT id FROM dup);
            DELETE FROM pokemon_event WHERE pokemon_id IN (SELECT id FROM dup);
            DELETE FROM pokemon WHERE id IN (SELECT id FROM dup);
            DROP TABLE dup
        """.trimIndent()

        /**
         * v12: storage cards with a nickname used to create a "?" Pokémon each time OCR read the
         * nickname a little differently (hundreds of ghosts). Remove those without an OverPoke ID,
         * and merge Pokémon saved twice with the same species, weight and height (keep the one
         * with the OverPoke ID).
         */
        private val MIGRATION_12 = """
            CREATE TEMP TABLE pairs AS
              SELECT b.id AS drop_id, a.id AS keep_id FROM pokemon a JOIN pokemon b
                ON a.species_id = b.species_id AND a.weight = b.weight AND a.height = b.height AND a.id < b.id
               AND a.gone_at IS NULL AND b.gone_at IS NULL
               WHERE b.oid IS NULL
              UNION
              SELECT a.id, b.id FROM pokemon a JOIN pokemon b
                ON a.species_id = b.species_id AND a.weight = b.weight AND a.height = b.height AND a.id < b.id
               AND a.gone_at IS NULL AND b.gone_at IS NULL
               WHERE a.oid IS NULL AND b.oid IS NOT NULL;
            INSERT OR IGNORE INTO pokemon_tag (pokemon_id, tag) SELECT p.keep_id, t.tag FROM pairs p JOIN pokemon_tag t ON t.pokemon_id = p.drop_id;
            CREATE TEMP TABLE junk AS SELECT id FROM pokemon WHERE species_id = '?' AND oid IS NULL UNION SELECT drop_id FROM pairs;
            DELETE FROM pokemon_tag WHERE pokemon_id IN (SELECT id FROM junk);
            DELETE FROM pokemon_event WHERE pokemon_id IN (SELECT id FROM junk);
            DELETE FROM pokemon WHERE id IN (SELECT id FROM junk);
            DROP TABLE junk;
            DROP TABLE pairs
        """.trimIndent()

        /** v13: when a Pokémon was last seen defending a gym (can't be renamed meanwhile). */
        private val MIGRATION_13 = """
            ALTER TABLE pokemon ADD COLUMN in_gym_since INTEGER
        """.trimIndent()

        // Vivillon patterns: a Scatterbug/Spewpa's pattern (1–20 = PATTERNS index + 1, 21 = an icon
        // matching none learned), and the icons learned from Scatterbugs the user named after theirs.
        private val MIGRATION_14 = """
            ALTER TABLE pokemon ADD COLUMN pattern INTEGER;
            CREATE TABLE vivillon_icon (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                pattern INTEGER NOT NULL,
                fp TEXT NOT NULL,
                learned_at INTEGER NOT NULL
            )
        """.trimIndent()

        /** Saved battle parties (Battle → Party tab) and their 3 Pokémon. */
        private val MIGRATION_15 = """
            CREATE TABLE battle_party (
                name TEXT PRIMARY KEY, league TEXT,
                first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL
            );
            CREATE TABLE battle_party_member (
                party TEXT NOT NULL, slot INTEGER NOT NULL,
                cp INTEGER NOT NULL, card_name TEXT, pokemon_id INTEGER,
                PRIMARY KEY (party, slot)
            );
            CREATE TABLE IF NOT EXISTS unknown_card (cp INTEGER PRIMARY KEY, name TEXT NOT NULL, first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, scans INTEGER NOT NULL)
        """.trimIndent()

        /**
         * Parties made in OverPoke (not read from the game): the game scan never touches them.
         * A note per party, and a pin to keep favourites on top.
         */
        private val MIGRATION_16 = """
            ALTER TABLE battle_party ADD COLUMN custom INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE battle_party ADD COLUMN note TEXT;
            ALTER TABLE battle_party ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0
        """.trimIndent()

        @Volatile private var instance: Db? = null
        fun get(ctx: Context): Db = instance ?: synchronized(this) {
            instance ?: Db(ctx.applicationContext).also { instance = it }
        }

        val TRACKED_TABLES = listOf(
            "pokemon", "friend", "gift", "research_task", "item_count", "egg",
            "medal", "gym_badge", "route", "battle", "raid", "sticker", "postcard",
        )
        private val SOFT_DELETE = setOf("pokemon", "friend", "research_task", "egg")

        private val SCHEMA_V1 = """
            -- Pokémon you own (or owned). `oid` is the OverPoke ID from the nickname (0..32767).
            CREATE TABLE pokemon (
                id INTEGER PRIMARY KEY,
                oid INTEGER UNIQUE,
                species_id TEXT NOT NULL,
                nickname TEXT,
                cp INTEGER, hp INTEGER,
                level REAL,
                iv_atk INTEGER, iv_def INTEGER, iv_sta INTEGER,
                iv_exact INTEGER NOT NULL DEFAULT 0,
                purpose TEXT,
                shiny INTEGER NOT NULL DEFAULT 0, lucky INTEGER NOT NULL DEFAULT 0,
                shadow INTEGER NOT NULL DEFAULT 0, purified INTEGER NOT NULL DEFAULT 0,
                favorite INTEGER NOT NULL DEFAULT 0, costume INTEGER NOT NULL DEFAULT 0,
                background TEXT, size TEXT, gender TEXT,
                fast_move TEXT, charged_move1 TEXT, charged_move2 TEXT,
                caught_at TEXT, caught_place TEXT,
                first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, gone_at INTEGER
            );
            CREATE INDEX pokemon_species ON pokemon(species_id);
            CREATE TABLE pokemon_tag (
                pokemon_id INTEGER NOT NULL REFERENCES pokemon(id) ON DELETE CASCADE,
                tag TEXT NOT NULL,
                PRIMARY KEY (pokemon_id, tag)
            );
            -- Every observed change (power-up, evolution, rename…), for history views.
            CREATE TABLE pokemon_event (
                id INTEGER PRIMARY KEY,
                pokemon_id INTEGER NOT NULL REFERENCES pokemon(id) ON DELETE CASCADE,
                at INTEGER NOT NULL, kind TEXT NOT NULL, detail TEXT
            );

            CREATE TABLE friend (
                id INTEGER PRIMARY KEY,
                trainer_name TEXT NOT NULL UNIQUE,
                nickname TEXT,
                level INTEGER, team TEXT,
                friendship INTEGER,
                lucky INTEGER NOT NULL DEFAULT 0,
                friends_since TEXT, friends_since_exact INTEGER NOT NULL DEFAULT 0,
                last_gift_received INTEGER, last_gift_sent INTEGER,
                groups TEXT, note TEXT,
                first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, gone_at INTEGER
            );
            CREATE TABLE gift (
                id INTEGER PRIMARY KEY,
                friend_id INTEGER REFERENCES friend(id) ON DELETE SET NULL,
                direction TEXT NOT NULL CHECK (direction IN ('received','sent')),
                at INTEGER NOT NULL,
                stop_name TEXT, place TEXT, sticker TEXT,
                contents TEXT, pinned INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE research_task (
                id INTEGER PRIMARY KEY,
                source TEXT NOT NULL, story TEXT, step TEXT,
                text TEXT NOT NULL, progress INTEGER, goal INTEGER, reward TEXT,
                ends_at INTEGER, completed_at INTEGER,
                first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, gone_at INTEGER
            );

            -- Item bag snapshots: one row per item per sweep.
            CREATE TABLE item_count (
                at INTEGER NOT NULL, item TEXT NOT NULL, count INTEGER NOT NULL,
                PRIMARY KEY (at, item)
            );

            CREATE TABLE egg (
                id INTEGER PRIMARY KEY,
                km INTEGER NOT NULL, walked REAL,
                received_place TEXT, received_date TEXT,
                friend_id INTEGER REFERENCES friend(id) ON DELETE SET NULL,
                incubator TEXT, hatched_pokemon_id INTEGER REFERENCES pokemon(id) ON DELETE SET NULL,
                first_seen INTEGER NOT NULL, last_seen INTEGER NOT NULL, gone_at INTEGER
            );

            CREATE TABLE medal (
                name TEXT PRIMARY KEY, tier INTEGER, progress INTEGER, goal INTEGER, last_seen INTEGER NOT NULL
            );
            CREATE TABLE medal_snapshot (
                name TEXT NOT NULL, at INTEGER NOT NULL, progress INTEGER NOT NULL, PRIMARY KEY (name, at)
            );
            CREATE TABLE gym_badge (
                name TEXT PRIMARY KEY, tier INTEGER, progress INTEGER, last_visit INTEGER, last_seen INTEGER NOT NULL
            );
            CREATE TABLE route (
                id INTEGER PRIMARY KEY, name TEXT NOT NULL, creator TEXT, distance_km REAL,
                times_completed INTEGER NOT NULL DEFAULT 0, last_completed INTEGER, badge_tier INTEGER
            );

            CREATE TABLE battle (
                id INTEGER PRIMARY KEY, at INTEGER NOT NULL,
                kind TEXT NOT NULL, league TEXT, opponent TEXT,
                my_team TEXT, their_team TEXT, result TEXT, rating INTEGER
            );
            CREATE TABLE raid (
                id INTEGER PRIMARY KEY, at INTEGER NOT NULL,
                boss_species TEXT, tier TEXT, gym TEXT, remote INTEGER,
                result TEXT, caught INTEGER, shiny INTEGER, pokemon_id INTEGER REFERENCES pokemon(id) ON DELETE SET NULL,
                inviter_friend_id INTEGER REFERENCES friend(id) ON DELETE SET NULL
            );

            CREATE TABLE sticker (name TEXT PRIMARY KEY, count INTEGER NOT NULL, last_seen INTEGER NOT NULL);
            CREATE TABLE postcard (
                id INTEGER PRIMARY KEY, stop_name TEXT NOT NULL, place TEXT, sender TEXT,
                month TEXT, first_seen INTEGER NOT NULL
            );

            -- Raw checksums seen on screen (storage 664/775, bag 1551/1600, tag counts…).
            CREATE TABLE counter (key TEXT PRIMARY KEY, value INTEGER NOT NULL, max INTEGER, at INTEGER NOT NULL)
        """.trimIndent()
    }
}
