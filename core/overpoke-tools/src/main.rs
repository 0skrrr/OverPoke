//! Developer tools.
//!
//! ```text
//! overpoke-tools build <labels.tsv> <image_dir> <out.bin>   build classifier templates
//! overpoke-tools eval  <labels.tsv> <image_dir>             leave-one-out accuracy
//! overpoke-tools import <pvpoke.json> <pokeminers.json> <out.bin>  build game data
//! overpoke-tools facts <label> <ocr.txt>                     print facts read from a screen
//! overpoke-tools battle <ocr.txt>                             print what the battle-screen reader sees
//! overpoke-tools detail <ocr.txt>                             print what the detail-page reader sees
//! overpoke-tools extend <templates.bin> <labels.tsv> <dir>  add labelled images to existing templates
//! overpoke-tools eval-bin <templates.bin>                     leave-one-out accuracy of a template file
//! ```
//! `labels.tsv`: one `filename<TAB>label` per line. Lines starting with `#` are ignored.

mod import;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use overpoke_core::classify::Classifier;
use overpoke_core::thumb::{self, Thumb};

fn load(labels_path: &str, dir: &str) -> Result<Classifier, String> {
    let text = std::fs::read_to_string(labels_path).map_err(|e| format!("{labels_path}: {e}"))?;
    let mut label_ids: BTreeMap<String, u16> = BTreeMap::new();
    let mut rows = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (file, label) = line.split_once('\t').ok_or_else(|| format!("bad line: {line}"))?;
        rows.push((file.to_string(), label.trim().to_string()));
        let n = label_ids.len() as u16;
        label_ids.entry(label.trim().to_string()).or_insert(n);
    }
    let mut labels = vec![String::new(); label_ids.len()];
    for (l, i) in &label_ids {
        labels[*i as usize] = l.clone();
    }
    let mut templates: Vec<(u16, Thumb)> = Vec::new();
    for (file, label) in rows {
        let img = image::open(Path::new(dir).join(&file)).map_err(|e| format!("{file}: {e}"))?.to_rgba8();
        let (w, h) = img.dimensions();
        let t = thumb::thumbnail(img.as_raw(), w as usize, h as usize, w as usize * 4, 4)
            .ok_or_else(|| format!("{file}: thumbnail failed"))?;
        templates.push((label_ids[&label], t));
    }
    Ok(Classifier::new(labels, templates))
}

fn eval(c: &Classifier) {
    let mut ok = 0;
    for i in 0..c.len() {
        let (truth, t) = c.template(i);
        let p = c.classify_excluding(t, u32::MAX, i);
        if p.label == Some(truth) {
            ok += 1;
        } else {
            let got = p.label.map(|l| c.labels[l as usize].as_str()).unwrap_or("-");
            println!("MISS #{i}: {} → {got} (d={})", c.labels[truth as usize], p.distance);
        }
    }
    println!("leave-one-out: {ok}/{} correct, {} labels", c.len(), c.labels.len());
}

/// Append newly labelled images to an existing template file (the original screenshots behind
/// the existing templates don't need to exist any more).
fn extend(bin: &str, labels_path: &str, dir: &str) -> Result<(), String> {
    let old = Classifier::from_bytes(&std::fs::read(bin).map_err(|e| e.to_string())?).ok_or("bad template file")?;
    let new = load(labels_path, dir)?;
    let mut labels = old.labels.clone();
    let mut templates: Vec<(u16, Thumb)> = (0..old.len()).map(|i| { let (l, t) = old.template(i); (l, *t) }).collect();
    let mut skipped = 0;
    for i in 0..new.len() {
        let (l, t) = new.template(i);
        let name = &new.labels[l as usize];
        // Near-identical examples of the same screen add size, not knowledge.
        let dup = templates.iter().any(|(el, et)| labels[*el as usize] == *name && overpoke_core::thumb::distance(et, t) <= 2);
        if dup {
            skipped += 1;
            continue;
        }
        let id = match labels.iter().position(|x| x == name) {
            Some(p) => p as u16,
            None => {
                labels.push(name.clone());
                (labels.len() - 1) as u16
            }
        };
        templates.push((id, *t));
    }
    let c = Classifier::new(labels, templates);
    std::fs::write(bin, c.to_bytes()).map_err(|e| e.to_string())?;
    println!("{} → {} templates ({skipped} near-duplicates skipped), {} labels", old.len(), c.len(), c.labels.len());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let res = match args.get(1).map(String::as_str) {
        Some("build") if args.len() == 5 => load(&args[2], &args[3]).and_then(|c| {
            std::fs::write(&args[4], c.to_bytes()).map_err(|e| e.to_string())?;
            println!("{} templates, {} labels → {}", c.len(), c.labels.len(), args[4]);
            Ok(())
        }),
        Some("eval") if args.len() == 4 => load(&args[2], &args[3]).map(|c| eval(&c)),
        Some("eval-old") if args.len() == 4 => load(&args[2], &args[3]).map(|c| {
            let mut ok = 0;
            let mut worst_correct = 0;
            for i in 0..c.len() {
                let (truth, t) = c.template(i);
                let p = c.classify_excluding(t, u32::MAX, i);
                if p.label == Some(truth) {
                    ok += 1;
                    worst_correct = worst_correct.max(p.distance);
                } else {
                    let got = p.label.map(|l| c.labels[l as usize].as_str()).unwrap_or("-");
                    println!("MISS #{i}: {} → {got} (d={})", c.labels[truth as usize], p.distance);
                }
            }
            println!("leave-one-out: {ok}/{} correct; worst correct distance {worst_correct}", c.len());
        }),
        Some("import") if args.len() == 5 => import::run(&args[2], &args[3], &args[4]),
        Some("extend") if args.len() == 5 => extend(&args[2], &args[3], &args[4]),
        Some("eval-bin") if args.len() == 3 => std::fs::read(&args[2])
            .map_err(|e| e.to_string())
            .and_then(|b| Classifier::from_bytes(&b).ok_or_else(|| "bad template file".to_string()))
            .map(|c| eval(&c)),
        Some("battle") if args.len() == 3 => std::fs::read_to_string(&args[2]).map_err(|e| e.to_string()).map(|t| {
            match overpoke_core::battle::read(&overpoke_core::detail::parse_lines(&t)) {
                Some(b) => println!("me {:?} CP {:?} · bench {:?} · them {} CP {}", b.my_name, b.my_cp, b.bench, b.their_name, b.their_cp),
                None => println!("not a battle screen"),
            }
        }),
        Some("detail") if args.len() == 3 => std::fs::read_to_string(&args[2]).map_err(|e| e.to_string()).map(|t| {
            let lines = overpoke_core::detail::parse_lines(&t);
            println!("{:#?}", overpoke_core::detail::read_page(&lines));
            match overpoke_core::gamedata::embedded().and_then(|g| overpoke_core::detail::resolve(g, &lines)) {
                Some(s) => println!("RESOLVED {} · {} candidates · shadow {}", s.species.id, s.candidates.len(), s.shadow),
                None => println!("UNRESOLVED"),
            }
        }),
        Some("bars") if args.len() == 4 => image::open(&args[2]).map_err(|e| e.to_string()).and_then(|img| {
            let img = img.to_rgba8();
            let (w, h) = img.dimensions();
            let lines = overpoke_core::detail::parse_lines(&std::fs::read_to_string(&args[3]).map_err(|e| e.to_string())?);
            println!("{:?}", overpoke_core::appraisal::read_bars(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &lines));
            Ok(())
        }),
        Some("tier") if args.len() == 4 => image::open(&args[2]).map_err(|e| e.to_string()).and_then(|img| {
            let img = img.to_rgba8();
            let (w, h) = img.dimensions();
            let lines = overpoke_core::detail::parse_lines(&std::fs::read_to_string(&args[3]).map_err(|e| e.to_string())?);
            println!("{:?}", overpoke_core::badges::gym_tier(img.as_raw(), w as usize, h as usize, w as usize * 4, 4, &lines));
            Ok(())
        }),
        Some("resolve") if args.len() >= 3 => std::fs::read_to_string(&args[2]).map_err(|e| e.to_string()).map(|t| {
            let lines = overpoke_core::detail::parse_lines(&t);
            let p = overpoke_core::detail::read_page(&lines);
            println!("types {:?} weight {:?} height {:?} candy {:?}", p.types, p.weight, p.height, p.candy);
            let g = overpoke_core::gamedata::embedded().unwrap();
            let hint = overpoke_core::appraisal::read_caught(&lines).map(|c| c.species);
            let prefer = args.get(3).map(|s| s.as_str()).filter(|s| !s.is_empty() && *s != "-");
            let ivs = args.get(4).and_then(|v| {
                let n: Vec<u8> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                (n.len() == 3).then(|| [n[0], n[1], n[2]])
            });
            let r = overpoke_core::detail::resolve_prefer(g, &lines, ivs, hint.as_deref(), prefer);
            if let Some(s) = &r {
                println!("cp {:?} hp {:?} stardust {:?} lucky {}", s.page.cp, s.page.hp_max, s.page.stardust_cost, s.page.lucky);
                for c in s.candidates.iter().take(12) {
                    println!("  L{} {}/{}/{}", overpoke_core::ivcalc::level_of(c.level_idx), c.iv.atk, c.iv.def, c.iv.sta);
                }
            }
            println!("{:?}", r.map(|s| (s.species.id.clone(), s.candidates.len())));
        }),
        Some("size") if args.len() == 5 => {
            let g = overpoke_core::gamedata::embedded().unwrap();
            let ok = g.species(&args[2]).map(|s| {
                let (w, h) = overpoke_core::gamedata::plausible_size(s, args[3].parse().ok(), args[4].parse().ok());
                w && h
            });
            println!("{}", ok.unwrap_or(true));
            Ok(())
        }
        Some("content") if args.len() == 3 => std::fs::read_to_string(&args[2]).map_err(|e| e.to_string()).map(|t| {
            println!("{}", overpoke_core::screens::content_label(&overpoke_core::detail::parse_lines(&t)).unwrap_or("-"));
        }),
        Some("facts") if args.len() == 4 => std::fs::read_to_string(&args[3]).map_err(|e| e.to_string()).map(|t| {
            let lines = overpoke_core::detail::parse_lines(&t);
            for f in overpoke_core::screens::read(&args[2], &lines) {
                println!("{f:?}");
            }
        }),
        _ => Err("usage: overpoke-tools build <labels.tsv> <dir> <out.bin> | eval <labels.tsv> <dir> | import <pvpoke.json> <pokeminers.json> <out.bin>".into()),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
