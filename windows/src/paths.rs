// Where Atoll keeps its files. Must match skill/scripts/atoll.py and pick_icon.py.
use std::path::PathBuf;

fn env(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn local() -> PathBuf {
    env("LOCALAPPDATA").unwrap_or_else(|| env("HOME").unwrap_or_default().join(".local/share")).join("atoll")
}

/// Task files, commands and the island's status (cleared at start-up of files from before the last boot).
pub fn run_dir() -> PathBuf {
    env("ATOLL_RUN_DIR").unwrap_or_else(|| local().join("run"))
}

/// Settings shared with pick_icon.py: icon, icon_file, float_at, float_size.
pub fn settings() -> PathBuf {
    env("ATOLL_SETTINGS").unwrap_or_else(|| env("APPDATA").map(|d| d.join("atoll").join("atoll.json")).unwrap_or_else(|| local().join("atoll.json")))
}

/// The skill folder: the island lives in <skill>\bin, the components in <skill>\extension\...\
pub fn skill() -> PathBuf {
    if let Some(s) = env("ATOLL_SKILL") {
        return s;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let mut d = exe.parent().map(PathBuf::from).unwrap_or_default();
    for _ in 0..4 {
        if d.join("extension").join(EXT).is_dir() {
            return d;
        }
        if d.join("skill").join("extension").join(EXT).is_dir() {
            return d.join("skill");
        }
        if !d.pop() {
            break;
        }
    }
    env("USERPROFILE").unwrap_or_default().join(".claude").join("skills").join("atoll")
}

pub const EXT: &str = "atoll@iishutdown.github.io";

pub fn ext() -> PathBuf {
    skill().join("extension").join(EXT)
}

/// The user's own icon picture, copied here (pick_icon.py uses the same folder).
pub fn icons() -> PathBuf {
    local().join("icons")
}
