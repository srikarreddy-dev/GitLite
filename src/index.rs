//! Persistent staging index mapping safe relative paths to blob IDs.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path};

const HEADER: &str = "GITLITE-INDEX-V1";

pub(crate) fn validate_path(path: &str) -> Result<(), String> {
    let relative = Path::new(path);
    if path.is_empty() || path.contains('\\') || relative.is_absolute()
        || relative.components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(format!("unsafe repository path: {}", path));
    }
    Ok(())
}

fn valid_object_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    output
}

fn unhex(value: &str) -> Result<String, String> {
    if !value.len().is_multiple_of(2) {
        return Err("invalid hex path in index".into());
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.as_bytes().as_chunks::<2>().0 {
        let text = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
        bytes.push(u8::from_str_radix(text, 16).map_err(|e| e.to_string())?);
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Index {
    entries: BTreeMap<String, String>,
}

impl Index {
    pub fn stage(&mut self, path: &str, object_id: &str) -> Result<(), String> {
        validate_path(path)?;
        if !valid_object_id(object_id) {
            return Err("invalid blob object ID".into());
        }
        self.entries.insert(path.to_string(), object_id.to_string());
        Ok(())
    }

    pub fn unstage(&mut self, path: &str) -> bool {
        self.entries.remove(path).is_some()
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, String> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.to_string()),
        };
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err("invalid GitLite index header".into());
        }
        let mut index = Self::default();
        for line in lines {
            let (encoded_path, object_id) = line.split_once(' ').ok_or("invalid index entry")?;
            let decoded_path = unhex(encoded_path)?;
            if index.entries.contains_key(&decoded_path) {
                return Err("duplicate path in GitLite index".into());
            }
            index.stage(&decoded_path, object_id)?;
            if index.entries.len() > 1_000_000 {
                return Err("index entry limit exceeded".into());
            }
        }
        Ok(index)
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        let parent = path.parent().ok_or("index path has no parent")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut content = format!("{}\n", HEADER);
        for (file, object_id) in &self.entries {
            content.push_str(&format!("{} {}\n", hex(file.as_bytes()), object_id));
        }
        let temp = parent.join(format!(".index-{}.tmp", std::process::id()));
        fs::write(&temp, content).map_err(|e| e.to_string())?;
        fs::rename(temp, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Repository;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "gitlite-index-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn index_round_trip_and_unstage() {
        let root = temp_dir();
        let path = root.join("index");
        let mut index = Index::default();
        index.stage("src/main.rs", "0123456789abcdef").unwrap();
        index.stage("README.md", "fedcba9876543210").unwrap();
        index.save(&path).unwrap();
        let mut loaded = Index::load(&path).unwrap();
        assert_eq!(loaded.entries().len(), 2);
        assert!(loaded.unstage("README.md"));
        assert!(!loaded.unstage("README.md"));
        loaded.save(&path).unwrap();
        assert_eq!(Index::load(&path).unwrap().entries().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn index_rejects_unsafe_paths_and_malformed_ids() {
        let mut index = Index::default();
        assert!(index.stage("../escape", "0123456789abcdef").is_err());
        assert!(index.stage("/absolute", "0123456789abcdef").is_err());
        assert!(index.stage("file", "not-an-id").is_err());
    }

    #[test]
    fn repository_stages_reopens_and_commits_files() {
        let root = temp_dir();
        let repo = Repository::init(&root).unwrap();
        fs::write(root.join("hello.txt"), b"hello staged world").unwrap();
        let blob = repo.stage_file("hello.txt").unwrap();
        assert_eq!(repo.staged_files().unwrap().get("hello.txt"), Some(&blob));
        let reopened = Repository::open(&root).unwrap();
        assert_eq!(reopened.staged_files().unwrap().len(), 1);
        let commit = reopened.commit_staged("add hello file").unwrap();
        assert_eq!(reopened.head_id().unwrap().as_deref(), Some(commit.as_str()));
        assert!(reopened.staged_files().unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_refuses_missing_files_and_empty_commits() {
        let root = temp_dir();
        let repo = Repository::init(&root).unwrap();
        assert!(repo.stage_file("../outside").is_err());
        assert!(repo.stage_file("missing.txt").is_err());
        assert!(repo.commit_staged("nothing staged").is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
