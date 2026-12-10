//! Read-only commit snapshot comparison; no worktree changes.
use crate::Repository;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
pub enum ChangeKind { Added, Removed, Modified }

#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub kind: ChangeKind,
}

fn decode(value: &str) -> Result<String, String> {
    let (pairs, rest) = value.as_bytes().as_chunks::<2>();
    if !rest.is_empty() { return Err("invalid hex".into()); }
    let mut bytes = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let text = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
        bytes.push(u8::from_str_radix(text,16).map_err(|e| e.to_string())?);
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

impl Repository {
    pub fn snapshot_files(&self, id: &str) -> Result<BTreeMap<String,String>,String> {
        let obj = self.read_object(id)?;
        if obj.kind != "commit" { return Err("expected commit".into()); }
        let content = String::from_utf8(obj.data).map_err(|e| e.to_string())?;
        let mut lines = content.lines();
        if lines.next() != Some("gitlite-commit-v1") { return Err("invalid header".into()); }
        lines.next().and_then(|l| l.strip_prefix("parent ")).ok_or("missing parent")?;
        let message = lines.next().and_then(|l| l.strip_prefix("message ")).ok_or("missing message")?;
        decode(message)?;
        let mut files = BTreeMap::new();
        for line in lines {
            let (path,blob) = line.strip_prefix("file ").and_then(|l| l.split_once(' ')).ok_or("invalid file entry")?;
            let path = decode(path)?;
            crate::index::validate_path(&path)?;
            if self.read_object(blob)?.kind != "blob" { return Err("expected blob".into()); }
            if files.insert(path,blob.to_owned()).is_some() { return Err("duplicate path".into()); }
            if files.len() > 100000 { return Err("snapshot file limit exceeded".into()); }
        }
        Ok(files)
    }

    pub fn diff_commits(&self, old: &str, new: &str) -> Result<Vec<Change>,String> {
        let a = self.snapshot_files(old)?;
        let b = self.snapshot_files(new)?;
        let paths: BTreeSet<_> = a.keys().chain(b.keys()).collect();
        let mut changes = Vec::new();
        for path in paths {
            let kind = match (a.get(path),b.get(path)) {
                (None,Some(_)) => ChangeKind::Added,
                (Some(_),None) => ChangeKind::Removed,
                (Some(x),Some(y)) if x != y => ChangeKind::Modified,
                _ => continue,
            };
            changes.push(Change {path:path.clone(),kind});
        }
        Ok(changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_snapshots() {
        let root = std::env::temp_dir().join(format!("gitlite-diff-{}",std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let repo = Repository::init(&root).unwrap();
        let x = repo.write_blob(b"x").unwrap();
        let y = repo.write_blob(b"y").unwrap();
        let a = repo.commit("old",&BTreeMap::from([("gone".into(),x.clone()),("same".into(),x.clone()),("mod".into(),x.clone())])).unwrap();
        let b = repo.commit("new",&BTreeMap::from([("new".into(),y.clone()),("same".into(),x),("mod".into(),y)])).unwrap();
        assert_eq!(repo.diff_commits(&a,&b).unwrap(),vec![
            Change{path:"gone".into(),kind:ChangeKind::Removed},
            Change{path:"mod".into(),kind:ChangeKind::Modified},
            Change{path:"new".into(),kind:ChangeKind::Added}]);
        assert!(repo.diff_commits(&a,&a).unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
