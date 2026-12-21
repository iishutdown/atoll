// `atoll-island --preview OUT_DIR`: plays a few made-up moments without a window and saves pictures of them,
// so the island can be checked on any computer (also in CI, and on Linux while developing).
use crate::island::{now, write_json, Island};
use serde_json::json;
use std::path::PathBuf;

pub fn run(args: &[String]) {
    let out = PathBuf::from(args.first().cloned().unwrap_or_else(|| "preview".into()));
    let scale: f32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let _ = std::fs::create_dir_all(&out);
    let tmp = std::env::temp_dir().join(format!("atoll-preview-{}", std::process::id()));
    let dir = tmp.join("run");
    let _ = std::fs::create_dir_all(&dir);
    let mut isle = Island::new(dir.clone(), crate::paths::ext(), tmp.join("atoll.json"));
    let errors = &isle.comps.errors;
    if !errors.is_empty() {
        eprintln!("component errors: {errors:?}");
    }
    let t0 = now();
    let task = |id: &str, extra: serde_json::Value| {
        let mut t = json!({"id": id, "title": "Copying your photos", "detail": "790 of 1,870 files", "state": "running",
            "percent": 42, "eta_seconds": 900, "started": t0 - 120.0, "updated": now()});
        for (k, v) in extra.as_object().unwrap() {
            t[k] = v.clone();
        }
        write_json(&dir.join(format!("{id}.json")), &t);
    };
    let mut shots = vec![];
    let mut frame = |isle: &mut Island, name: &str, secs: f32| {
        let steps = (secs * 60.0) as usize;
        for _ in 0..steps {
            isle.tick(1.0 / 60.0);
        }
        let pix = isle.render(scale);
        let p = out.join(format!("{name}.png"));
        pix.save_png(&p).expect("save");
        shots.push(p);
    };
    frame(&mut isle, "01-idle", 1.0);
    task("copy", json!({"show": "transfer", "data": {"from": "Laptop", "to": "PHOTOS"}}));
    isle.refresh();
    frame(&mut isle, "02-start", 0.15);
    frame(&mut isle, "03-running", 1.2);
    isle.pointer(20.0, 10.0);
    frame(&mut isle, "04-hover", 0.3);
    frame(&mut isle, "05-card", 1.0);
    isle.leave();
    frame(&mut isle, "06-closed", 1.0);
    let _ = std::fs::remove_file(dir.join("copy.json"));
    task("build", json!({"title": "Building the app", "percent": null, "steps": {"done": 2, "total": 6}, "detail": "Installing the database"}));
    task("watch", json!({"title": "Watching the logs", "percent": null, "show": "graph", "data": {"values": [3, 8, 5, 12, 9, 14, 11, 17]}, "started": t0 - 60.0}));
    isle.refresh();
    frame(&mut isle, "07-steps-and-more", 1.0);
    task("swap", json!({"title": "Photos copied", "state": "action", "nonce": "n1", "detail": "1. Unplug PHOTOS. It is safe to remove.\n2. Plug in the other drive.",
        "buttons": [{"key": "done", "label": "I've done it"}, {"key": "later", "label": "Later"}]}));
    isle.refresh();
    frame(&mut isle, "08-ask", 0.2);
    frame(&mut isle, "09-ask-open", 1.0);
    let hit = isle.hits.first().cloned();
    if let Some(h) = hit {
        isle.click(h.rect.0 + 4.0, h.rect.1 + 4.0);
    }
    let answer = std::fs::read_to_string(dir.join("swap.answer")).unwrap_or_default();
    println!("answer file after clicking the main button: {answer}");
    for id in ["swap", "build", "watch"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
    }
    task("done", json!({"title": "Backup", "state": "done", "detail": "1,870 photos copied", "percent": 100}));
    isle.refresh();
    frame(&mut isle, "10-done-confetti", 0.5);
    frame(&mut isle, "11-done", 1.5);
    let _ = std::fs::remove_dir_all(&tmp);
    println!("{} pictures in {}", shots.len(), out.display());
}
