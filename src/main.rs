use gitlite::Repository;
use std::env;
use std::fs;
use std::io::{self, Write};

fn usage() {
    eprintln!("usage: gitlite init [directory] | add <file> | status | commit -m <message> | hash-object <file> | cat-object <id> | rev-parse HEAD | branch <name> | switch-ref <name> | log | inspect [limit]");
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("");
    match command {
        "init" => {
            let path = args.get(2).map(String::as_str).unwrap_or(".");
            Repository::init(path)?;
            println!("Initialized empty GitLite repository in {}/.gitlite", path);
        }
        "add" => {
            let path = args.get(2).ok_or("add requires a file path")?;
            let repo = Repository::open(".")?;
            let id = repo.stage_file(path)?;
            println!("staged {} ({})", path, id);
        }
        "status" => {
            let repo = Repository::open(".")?;
            let entries = repo.staged_files()?;
            if entries.is_empty() {
                println!("No staged files.");
            } else {
                for path in entries.keys() {
                    println!("A  {}", path);
                }
            }
        }
        "commit" => {
            if args.get(2).map(String::as_str) != Some("-m") {
                return Err("commit requires -m <message>".into());
            }
            let message = args.get(3).ok_or("commit message is missing")?;
            let repo = Repository::open(".")?;
            println!("{}", repo.commit_staged(message)?);
        }
        "branch" => {
            let name = args.get(2).ok_or("branch requires a name")?;
            Repository::open(".")?.create_branch(name)?;
        }
        "switch-ref" => {
            let name = args.get(2).ok_or("switch-ref requires a name")?;
            Repository::open(".")?.switch_ref(name)?;
        }
        "log" => {
            for id in Repository::open(".")?.history(100)? { println!("{id}"); }
        }
        "inspect" => {
            if args.len() > 3 {
                return Err("inspect accepts an optional history limit".into());
            }
            let limit = args.get(2).map(|value| value.parse::<usize>())
                .transpose().map_err(|_| "invalid inspection limit")?.unwrap_or(100);
            let report = Repository::open(".")?.inspect_history(limit)?;
            println!(
                "{{\"schema_version\":1,\"commits\":{},\"unique_blobs\":{},\"history_limit_reached\":{}}}",
                report.commits, report.unique_blobs, report.history_limit_reached
            );
        }
        "diff" => {
            let old = args.get(2).ok_or("diff requires old commit")?;
            let new = args.get(3).ok_or("diff requires new commit")?;
            for change in Repository::open(".")?.diff_commits(old,new)? {
                println!("{:?}\t{}",change.kind,change.path);
            }
        }
        "diff-text" => {
            let old=args.get(2).ok_or("old commit required")?;
            let new=args.get(3).ok_or("new commit required")?;
            let path=args.get(4).ok_or("path required")?;
            for edit in Repository::open(".")?.diff_text(old,new,path)? { println!("{edit:?}"); }
        }
        "export" => {
            let id=args.get(2).ok_or("commit required")?;
            let path=args.get(3).ok_or("new output directory required")?;
            println!("exported {} files",Repository::open(".")?.export_commit(id,path)?);
        }
        "hash-object" => {
            let path = args.get(2).ok_or("hash-object requires a file path")?;
            let data = fs::read(path).map_err(|e| e.to_string())?;
            let repo = Repository::open(".")?;
            println!("{}", repo.write_blob(&data)?);
        }
        "cat-object" => {
            let id = args.get(2).ok_or("cat-object requires an object ID")?;
            let repo = Repository::open(".")?;
            let object = repo.read_object(id)?;
            io::stdout().write_all(&object.data).map_err(|e| e.to_string())?;
        }
        "rev-parse" if args.get(2).map(String::as_str) == Some("HEAD") => {
            let repo = Repository::open(".")?;
            println!("{}", repo.head_id()?.unwrap_or_else(|| "unborn".into()));
        }
        _ => {
            usage();
            return Err("invalid command".into());
        }
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("gitlite: {}", error);
        std::process::exit(1);
    }
}
