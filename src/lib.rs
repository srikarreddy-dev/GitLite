//! GitLite: a deliberately small content-addressed object store.
//! FNV-1a is used for educational identity only; it is not cryptographically secure.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

pub mod inspection;
pub mod index;
pub mod history;
pub mod diff;
pub mod textdiff;
pub mod export;
use index::Index;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub kind: String,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub struct ObjectStore {
    root: PathBuf,
}

impl ObjectStore {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self { root: root.as_ref().to_path_buf() }
    }

    fn id_for(kind: &str, data: &[u8]) -> String {
        let header = format!("{} {}\0", kind, data.len());
        let mut hash: u64 = 0xcbf29ce484222325;
        for byte in header.as_bytes().iter().chain(data.iter()) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        format!("{:016x}", hash)
    }

    fn object_path(&self, id: &str) -> Result<PathBuf, String> {
        if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Err("object ID must be 16 lowercase hexadecimal characters".into());
        }
        Ok(self.root.join(&id[..2]).join(&id[2..]))
    }

    pub fn write_object(&self, kind: &str, data: &[u8]) -> Result<String, String> {
        if kind.is_empty() || !kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
            return Err("invalid object kind".into());
        }
        let id = Self::id_for(kind, data);
        let path = self.object_path(&id)?;
        if path.exists() {
            let existing = self.read_object(&id)?;
            if existing.kind == kind && existing.data == data {
                return Ok(id);
            }
            return Err("object hash collision detected".into());
        }
        let parent = path.parent().ok_or("object path has no parent")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let mut encoded = format!("{} {}\n", kind, data.len()).into_bytes();
        encoded.extend_from_slice(data);
        let temp = parent.join(format!(".tmp-{}", std::process::id()));
        {
            let mut file = fs::File::create(&temp).map_err(|e| e.to_string())?;
            file.write_all(&encoded).map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
        }
        match fs::rename(&temp, &path) {
            Ok(()) => Ok(id),
            Err(error) if path.exists() => {
                let _ = fs::remove_file(&temp);
                let existing = self.read_object(&id)?;
                if existing.kind == kind && existing.data == data { Ok(id) } else { Err(error.to_string()) }
            }
            Err(error) => {
                let _ = fs::remove_file(&temp);
                Err(error.to_string())
            }
        }
    }

    pub fn read_object(&self, id: &str) -> Result<Object, String> {
        let path = self.object_path(id)?;
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let newline = bytes.iter().position(|b| *b == b'\n').ok_or("object header is incomplete")?;
        let header = std::str::from_utf8(&bytes[..newline]).map_err(|e| e.to_string())?;
        let (kind, length) = header.split_once(' ').ok_or("object header is invalid")?;
        let expected_len: usize = length.parse().map_err(|_| "object length is invalid")?;
        let data = bytes[newline + 1..].to_vec();
        if data.len() != expected_len {
            return Err("object length does not match header".into());
        }
        if Self::id_for(kind, &data) != id {
            return Err("object integrity check failed".into());
        }
        Ok(Object { kind: kind.to_string(), data })
    }
}

#[derive(Debug)]
pub struct Repository {
    metadata: PathBuf,
    objects: ObjectStore,
}

impl Repository {
    pub fn init(root: impl AsRef<Path>) -> Result<Self, String> {
        let metadata = root.as_ref().join(".gitlite");
        if metadata.exists() {
            return Err("repository already exists".into());
        }
        fs::create_dir_all(metadata.join("objects")).map_err(|e| e.to_string())?;
        fs::create_dir_all(metadata.join("refs/heads")).map_err(|e| e.to_string())?;
        fs::write(metadata.join("HEAD"), b"refs/heads/main\n").map_err(|e| e.to_string())?;
        Ok(Self { objects: ObjectStore::new(metadata.join("objects")), metadata })
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self, String> {
        let metadata = root.as_ref().join(".gitlite");
        if !metadata.join("HEAD").is_file() || !metadata.join("objects").is_dir() {
            return Err("not a GitLite repository".into());
        }
        Ok(Self { objects: ObjectStore::new(metadata.join("objects")), metadata })
    }

    pub fn write_blob(&self, data: &[u8]) -> Result<String, String> {
        self.objects.write_object("blob", data)
    }

    fn index_path(&self) -> PathBuf {
        self.metadata.join("index")
    }

    pub fn stage_blob(&self, path: &str, object_id: &str) -> Result<(), String> {
        index::validate_path(path)?;
        let object = self.objects.read_object(object_id)?;
        if object.kind != "blob" {
            return Err(format!("{} is not a blob", object_id));
        }
        let mut staged = Index::load(self.index_path())?;
        staged.stage(path, object_id)?;
        staged.save(self.index_path())
    }

    pub fn stage_file(&self, path: &str) -> Result<String, String> {
        index::validate_path(path)?;
        let root = self.metadata.parent().ok_or("repository root is missing")?;
        let canonical_root = fs::canonicalize(root).map_err(|e| e.to_string())?;
        let canonical_file = fs::canonicalize(root.join(path)).map_err(|e| e.to_string())?;
        if !canonical_file.starts_with(&canonical_root) {
            return Err("staged file resolves outside the repository".into());
        }
        if !canonical_file.is_file() {
            return Err("only regular files can be staged".into());
        }
        let data = fs::read(canonical_file).map_err(|e| e.to_string())?;
        let object_id = self.write_blob(&data)?;
        self.stage_blob(path, &object_id)?;
        Ok(object_id)
    }

    pub fn unstage_file(&self, path: &str) -> Result<bool, String> {
        index::validate_path(path)?;
        let mut staged = Index::load(self.index_path())?;
        let removed = staged.unstage(path);
        if removed {
            staged.save(self.index_path())?;
        }
        Ok(removed)
    }

    pub fn staged_files(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(Index::load(self.index_path())?.entries().clone())
    }

    pub fn commit_staged(&self, message: &str) -> Result<String, String> {
        let entries = self.staged_files()?;
        if entries.is_empty() {
            return Err("there are no staged files".into());
        }
        let id = self.commit(message, &entries)?;
        Index::default().save(self.index_path())?;
        Ok(id)
    }

    fn head_ref(&self) -> Result<PathBuf, String> {
        let head = fs::read_to_string(self.metadata.join("HEAD")).map_err(|e| e.to_string())?;
        let reference = head.trim();
        if !reference.starts_with("refs/heads/") || reference.contains("..") || reference.contains('\\') {
            return Err("HEAD contains an unsupported reference".into());
        }
        Ok(self.metadata.join(reference))
    }

    pub fn head_id(&self) -> Result<Option<String>, String> {
        let path = self.head_ref()?;
        match fs::read_to_string(path) {
            Ok(value) => Ok(Some(value.trim().to_string())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn commit(&self, message: &str, files: &BTreeMap<String, String>) -> Result<String, String> {
        if message.trim().is_empty() {
            return Err("commit message must be non-empty".into());
        }
        let parent = self.head_id()?.unwrap_or_else(|| "-".to_string());
        let mut body = format!("gitlite-commit-v1\nparent {}\nmessage {}\n", parent, hex(message.as_bytes()));
        for (path, object_id) in files {
            let relative = Path::new(path);
            if path.is_empty() || path.contains('\\') || relative.is_absolute()
                || relative.components().any(|c| !matches!(c, Component::Normal(_))) {
                return Err(format!("unsafe repository path: {}", path));
            }
            let object = self.objects.read_object(object_id)?;
            if object.kind != "blob" {
                return Err(format!("{} is not a blob", object_id));
            }
            body.push_str(&format!("file {} {}\n", hex(path.as_bytes()), object_id));
        }
        let id = self.objects.write_object("commit", body.as_bytes())?;
        let reference = self.head_ref()?;
        let parent_dir = reference.parent().ok_or("reference has no parent")?;
        fs::create_dir_all(parent_dir).map_err(|e| e.to_string())?;
        let temp = parent_dir.join(format!(".main-{}.tmp", std::process::id()));
        fs::write(&temp, format!("{}\n", id)).map_err(|e| e.to_string())?;
        fs::rename(temp, reference).map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn read_object(&self, id: &str) -> Result<Object, String> {
        self.objects.read_object(id)
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "gitlite-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn object_round_trip_and_deduplication() {
        let root = temp_dir();
        let store = ObjectStore::new(root.join("objects"));
        let first = store.write_object("blob", b"hello world").unwrap();
        let second = store.write_object("blob", b"hello world").unwrap();
        assert_eq!(first, second);
        assert_eq!(store.read_object(&first).unwrap(), Object { kind: "blob".into(), data: b"hello world".to_vec() });
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn object_corruption_is_detected() {
        let root = temp_dir();
        let store = ObjectStore::new(root.join("objects"));
        let id = store.write_object("blob", b"original").unwrap();
        let path = store.object_path(&id).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(path, bytes).unwrap();
        assert!(store.read_object(&id).unwrap_err().contains("integrity"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_commits_advance_head() {
        let root = temp_dir();
        let repo = Repository::init(&root).unwrap();
        let blob = repo.write_blob(b"file contents").unwrap();
        let files = BTreeMap::from([("src/main.rs".to_string(), blob)]);
        let first = repo.commit("initial snapshot", &files).unwrap();
        assert_eq!(repo.head_id().unwrap().as_deref(), Some(first.as_str()));
        let second = repo.commit("second snapshot", &files).unwrap();
        assert_ne!(first, second);
        let commit = repo.read_object(&second).unwrap();
        assert_eq!(commit.kind, "commit");
        assert!(String::from_utf8(commit.data).unwrap().contains(&format!("parent {}", first)));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unsafe_paths_and_empty_messages_are_rejected() {
        let root = temp_dir();
        let repo = Repository::init(&root).unwrap();
        let blob = repo.write_blob(b"x").unwrap();
        let files = BTreeMap::from([("../outside".to_string(), blob.clone())]);
        assert!(repo.commit("bad path", &files).is_err());
        assert!(repo.commit("  ", &BTreeMap::new()).is_err());
        assert!(repo.commit("bad object", &BTreeMap::from([("file".into(), "not-an-object-id".into())])).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
