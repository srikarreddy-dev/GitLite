use gitlite::Repository;
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

#[test]
fn inspect_cli_reports_without_writes() {
    let root = std::env::temp_dir().join(format!("gitlite-inspect-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let repo = Repository::init(&root).unwrap();
    let blob = repo.write_blob(b"hello").unwrap();
    let files = BTreeMap::from([("a".into(), blob)]);
    let head = repo.commit("first", &files).unwrap();
    let run = |limit: &str| {
        Command::new(env!("CARGO_BIN_EXE_gitlite"))
            .current_dir(&root)
            .args(["inspect", limit])
            .output()
            .unwrap()
    };
    let output = run("1");
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(),
               r#"{"schema_version":1,"commits":1,"unique_blobs":1,"history_limit_reached":false}"#);
    assert!(!run("0").status.success());
    assert_eq!(repo.head_id().unwrap(), Some(head));
    fs::remove_dir_all(root).unwrap();
}
