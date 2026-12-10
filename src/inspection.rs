//! Inspect trusted local repository history; no garbage collection or writes.
use crate::Repository;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Inspection {
    pub commits: usize,
    pub unique_blobs: usize,
    pub history_limit_reached: bool,
}

impl Repository {
    /// Checks first-parent snapshots from HEAD. Does not inspect other refs.
    pub fn inspect_history(&self, max_commits: usize) -> Result<Inspection, String> {
        if !(1..=1000).contains(&max_commits) {
            return Err("inspection limit must be 1..1000".into());
        }
        let history = self.history(max_commits + 1)?;
        let mut blobs = BTreeSet::new();
        for id in history.iter().take(max_commits) {
            for blob in self.snapshot_files(id)?.into_values() {
                blobs.insert(blob);
                if blobs.len() > 100000 {
                    return Err("unique blob limit exceeded".into());
                }
            }
        }
        Ok(Inspection {
            commits: history.len().min(max_commits),
            unique_blobs: blobs.len(),
            history_limit_reached: history.len() > max_commits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs;
    #[test]
    fn deduplicated_history() {
        let root = std::env::temp_dir().join(format!("gitlite-inspect-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let repo = Repository::init(&root).unwrap();
        let blob = repo.write_blob(b"hello").unwrap();
        let files = BTreeMap::from([("a".into(), blob)]);
        repo.commit("first", &files).unwrap();
        repo.commit("second", &files).unwrap();
        assert_eq!(repo.inspect_history(2).unwrap(), Inspection {
            commits: 2, unique_blobs: 1, history_limit_reached: false,
        });
        assert!(repo.inspect_history(1).unwrap().history_limit_reached);
        assert!(repo.inspect_history(0).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
