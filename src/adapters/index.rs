//! The index on disk: one digest, one corpus and maybe one summary per
//! session, each valid for the stamp it was built at.
//!
//! ```text
//! <root>/<agent>/<id>.json          {stamp, session}
//! <root>/<agent>/<id>.txt           "<bytes> <modified_ms>\n" + corpus
//! <root>/<agent>/<id>.summary.json  {stamp, text}
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::domain::{Session, SessionKey};
use crate::ports::{Index, Located, Stamp, StoredSummary};

/// Bumped when the digest's shape or meaning changes, so old entries are rebuilt.
const VERSION: &str = "v5";

pub struct DiskIndex {
    root: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    stamp: Stamp,
    session: Session,
}

impl DiskIndex {
    pub fn new(cache: &Path) -> Self {
        Self { root: cache.join(VERSION) }
    }

    fn file(&self, key: &SessionKey, ext: &str) -> PathBuf {
        let safe: String = key.id.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
        self.root.join(key.agent.name()).join(format!("{safe}.{ext}"))
    }
}

/// Writes `bytes` to `path` whole or not at all.
fn write_atomic(path: &Path, bytes: &[u8]) {
    let Some(dir) = path.parent() else { return };
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(&tmp);
    }
}

fn header(stamp: Stamp) -> String {
    format!("{} {}\n", stamp.bytes, stamp.modified_ms)
}

impl Index for DiskIndex {
    fn session(&self, at: &Located) -> Option<Session> {
        let stored: Stored = serde_json::from_slice(&fs::read(self.file(&at.key, "json")).ok()?).ok()?;
        (stored.stamp == at.stamp).then_some(stored.session)
    }

    fn corpus(&self, at: &Located) -> Option<String> {
        let text = fs::read_to_string(self.file(&at.key, "txt")).ok()?;
        text.strip_prefix(&header(at.stamp)).map(str::to_string)
    }

    fn put(&self, at: &Located, session: &Session, corpus: &str) {
        write_atomic(&self.file(&at.key, "txt"), format!("{}{corpus}", header(at.stamp)).as_bytes());
        if let Ok(json) = serde_json::to_vec(&Stored { stamp: at.stamp, session: session.clone() }) {
            write_atomic(&self.file(&at.key, "json"), &json);
        }
    }

    fn summary(&self, key: &SessionKey) -> Option<StoredSummary> {
        serde_json::from_slice(&fs::read(self.file(key, "summary.json")).ok()?).ok()
    }

    fn put_summary(&self, key: &SessionKey, summary: &StoredSummary) {
        if let Ok(json) = serde_json::to_vec(summary) {
            write_atomic(&self.file(key, "summary.json"), &json);
        }
    }
}
