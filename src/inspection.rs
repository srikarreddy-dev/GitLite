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

#[derive(Debug, PartialEq, Eq)]
pub struct InspectionPolicy {
    pub schema_version: u32,
    pub revision: u32,
    pub max_commits: usize,
    pub max_unique_blobs: usize,
    pub require_complete: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct InspectionReview {
    pub revision: u32,
    pub report: Inspection,
    pub findings: Vec<&'static str>,
}

impl Repository {
    pub fn review_history(&self, policy: &InspectionPolicy) -> Result<InspectionReview, String> {
        if policy.schema_version != 1 || policy.revision == 0
            || policy.max_unique_blobs > 100000
        {
            return Err("invalid inspection policy".into());
        }
        let report = self.inspect_history(policy.max_commits)?;
        let mut findings = Vec::new();
        if policy.require_complete && report.history_limit_reached {
            findings.push("incomplete_history");
        }
        if report.unique_blobs > policy.max_unique_blobs {
            findings.push("blob_limit");
        }
        Ok(InspectionReview { revision: policy.revision, report, findings })
    }
}

impl Repository {
    /// Export a bounded, read-only metadata receipt for external cryptographic hashing.
    /// Requires a trusted repository with no concurrent writer.
    pub fn inspection_evidence(&self, policy: &InspectionPolicy) -> Result<Vec<u8>, String> {
        let review = self.review_history(policy)?;
        let history = self.history(policy.max_commits)?;
        if history.len() != review.report.commits {
            return Err("history changed during inspection".into());
        }
        let mut out = b"gitlite-inspection-v1\0".to_vec();
        fn push(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), String> {
            const MAX: usize = 1024 * 1024;
            if out.len() > MAX - 4 || bytes.len() > MAX - 4 - out.len() {
                return Err("evidence size limit".into());
            }
            out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            out.extend_from_slice(bytes);
            Ok(())
        }
        push(&mut out, &policy.revision.to_be_bytes())?;
        push(&mut out, &(policy.max_commits as u64).to_be_bytes())?;
        push(&mut out, &(policy.max_unique_blobs as u64).to_be_bytes())?;
        push(&mut out, &[u8::from(policy.require_complete)])?;
        push(&mut out, &(history.len() as u64).to_be_bytes())?;
        for id in &history {
            push(&mut out, id.as_bytes())?;
        }
        push(&mut out, &(review.report.unique_blobs as u64).to_be_bytes())?;
        push(&mut out, &[u8::from(review.report.history_limit_reached)])?;
        for finding in review.findings {
            push(&mut out, finding.as_bytes())?;
        }
        Ok(out)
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
        let mut policy = InspectionPolicy { schema_version: 1, revision: 2,
            max_commits: 1, max_unique_blobs: 0, require_complete: true };
        let review = repo.review_history(&policy).unwrap();
        assert_eq!(review.findings, vec!["incomplete_history", "blob_limit"]);
        policy.max_commits = 2;
        policy.max_unique_blobs = 1;
        assert!(repo.review_history(&policy).unwrap().findings.is_empty());
        let first = repo.inspection_evidence(&policy).unwrap();
        assert_eq!(first, repo.inspection_evidence(&policy).unwrap());
        policy.revision = 3;
        assert_ne!(first, repo.inspection_evidence(&policy).unwrap());
        policy.revision = 0;
        assert!(repo.review_history(&policy).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
