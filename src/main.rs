use gitlite::{ObjectStore, Repository};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

fn usage() {
    eprintln!("usage: gitlite init [directory] | hash-object <file> | cat-object <id> | rev-parse HEAD");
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
    let _ = ObjectStore::new(Path::new(".gitlite/objects"));
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("gitlite: {}", error);
        std::process::exit(1);
    }
}
