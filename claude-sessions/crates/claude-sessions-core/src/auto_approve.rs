//! The auto-approve switch and its last approval. Both live in files shared with `hooks/auto-approve.mjs`, not in
//! UserDefaults: `auto-approve/on` exists while the switch is on, `auto-approve/last.json` is written by the hook.

use crate::shell::parse_iso_date;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct AutoApprovePaths {
    /// Holds `on` and `last.json`.
    pub dir: PathBuf,
    /// The installed hook script.
    pub hook: PathBuf,
}

/// What the files say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AutoApprove {
    pub on: bool,
    pub hook_installed: bool,
    pub last: Option<LastApproval>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LastApproval {
    pub at: SystemTime,
    pub command: String,
    pub cwd: String,
}

impl AutoApprovePaths {
    /// The paths under a Claude config directory (`~/.claude`).
    pub fn under(claude: &Path) -> Self {
        Self {
            dir: claude.join("auto-approve"),
            hook: claude.join("hooks/auto-approve.mjs"),
        }
    }

    /// The files as they are now.
    pub fn read(&self) -> AutoApprove {
        AutoApprove {
            on: self.dir.join("on").exists(),
            hook_installed: self.hook.is_file(),
            last: self.last(),
        }
    }

    /// Creates or removes the switch file; setting the value it already has is not an error.
    pub fn set(&self, on: bool) -> io::Result<()> {
        let file = self.dir.join("on");
        if on {
            fs::create_dir_all(&self.dir)?;
            fs::write(file, "")
        } else {
            match fs::remove_file(file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        }
    }

    /// `None` for a missing, half written or malformed file.
    fn last(&self) -> Option<LastApproval> {
        let bytes = fs::read(self.dir.join("last.json")).ok()?;
        let json: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        let text = |key: &str| json.get(key)?.as_str();
        Some(LastApproval {
            at: parse_iso_date(text("at")?)?,
            command: text("command")?.to_string(),
            cwd: text("cwd")?.to_string(),
        })
    }
}
