//! Local branch refs and bounded first-parent history; never updates working files.
use crate::Repository;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

fn valid_branch(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.as_bytes()[0].is_ascii_alphanumeric()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl Repository {
    fn branch_path(&self, name: &str) -> Result<PathBuf, String> {
        if !valid_branch(name) { return Err("invalid branch name".into()); }
        Ok(self.metadata.join("refs/heads").join(name))
    }
    pub fn create_branch(&self, name: &str) -> Result<(), String> {
        let path = self.branch_path(name)?;
        let id = self.head_id()?.ok_or("HEAD has no commit")?;
        if self.read_object(&id)?.kind != "commit" { return Err("invalid HEAD".into()); }
        let mut file = fs::OpenOptions::new().create_new(true).write(true).open(path).map_err(|e| e.to_string())?;
        writeln!(file, "{id}").map_err(|e| e.to_string())
    }
    pub fn switch_ref(&self, name: &str) -> Result<(), String> {
        if !self.staged_files()?.is_empty() { return Err("staging index is not empty".into()); }
        let path = self.branch_path(name)?;
        let id = fs::read_to_string(path).map_err(|e| e.to_string())?;
        if self.read_object(id.trim())?.kind != "commit" { return Err("invalid branch ref".into()); }
        let temp = self.metadata.join("HEAD.tmp");
        fs::write(&temp, format!("refs/heads/{name}\n")).map_err(|e| e.to_string())?;
        fs::rename(temp, self.metadata.join("HEAD")).map_err(|e| e.to_string())
    }
    pub fn history(&self, limit: usize) -> Result<Vec<String>, String> {
        if limit > 10000 { return Err("history limit exceeds 10000".into()); }
        let mut next = self.head_id()?;
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        while let Some(id) = next {
            if result.len() >= limit { break; }
            if !seen.insert(id.clone()) { return Err("commit cycle".into()); }
            let object = self.read_object(&id)?;
            if object.kind != "commit" { return Err("expected commit".into()); }
            let body = String::from_utf8(object.data).map_err(|e| e.to_string())?;
            let mut lines = body.lines();
            if lines.next() != Some("gitlite-commit-v1") { return Err("invalid commit header".into()); }
            let parent = lines.next().and_then(|line| line.strip_prefix("parent ")).ok_or("missing parent")?;
            next = if parent == "-" { None } else { Some(parent.to_string()) };
            result.push(id);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn branches_and_history() {
        let root = std::env::temp_dir().join(format!("gitlite-history-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repo = Repository::init(&root).unwrap();
        let first = repo.commit("first", &BTreeMap::new()).unwrap();
        repo.create_branch("feature").unwrap();
        assert!(repo.create_branch("feature").is_err());
        assert!(repo.create_branch("../escape").is_err());
        let main = repo.commit("main", &BTreeMap::new()).unwrap();
        assert_eq!(repo.history(10).unwrap(), vec![main.clone(), first.clone()]);
        repo.switch_ref("feature").unwrap();
        let feature = repo.commit("feature", &BTreeMap::new()).unwrap();
        assert_eq!(repo.history(10).unwrap(), vec![feature, first]);
        repo.switch_ref("main").unwrap();
        assert_eq!(repo.head_id().unwrap(), Some(main));
        fs::remove_dir_all(root).unwrap();
    }
}
