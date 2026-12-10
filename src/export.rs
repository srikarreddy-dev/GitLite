//! Export a commit into a new directory, never overwrite existing paths.
use crate::Repository;
use std::fs;
use std::io::Write;
use std::path::Path;

const MAX_TOTAL:usize=64*1024*1024;
fn portable(path:&str)->bool{
    path.split('/').all(|part|{
        !part.is_empty()&&part!="."&&part!=".."&&part!=".gitlite"&&part.len()<=255
        &&part.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'.'||b==b'_'||b==b'-')
        &&!part.ends_with('.')
        &&!matches!(part.split('.').next().unwrap_or("").to_ascii_uppercase().as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")
    })
}
impl Repository{
    /// Trusted local parent directory; no concurrent modifications of output.
    pub fn export_commit(&self,id:&str,target:impl AsRef<Path>)->Result<usize,String>{
        let target=target.as_ref();
        let files=self.snapshot_files(id)?;
        let mut data=Vec::new();
        let mut size=0usize;
        let mut normalized=std::collections::BTreeSet::new();
        for (path,blob) in files{
            if !portable(&path)||!normalized.insert(path.to_ascii_lowercase()){return Err("unsafe or colliding export path".into())}
            let content=self.read_object(&blob)?.data;
            size=size.checked_add(content.len()).ok_or("export overflow")?;
            if size>MAX_TOTAL{return Err("export exceeds 64 MiB".into())}
            data.push((path,content));
        }
        for path in &normalized{
            let mut prefix=path.as_str();
            while let Some((parent,_))=prefix.rsplit_once('/'){
                if normalized.contains(parent){return Err("file/directory collision".into())}
                prefix=parent;
            }
        }
        fs::create_dir(target).map_err(|e|e.to_string())?;
        let result=(||->Result<usize,String>{
            for (path,content) in &data{
                let destination=target.join(path);
                let parent=destination.parent().ok_or("missing parent")?;
                fs::create_dir_all(parent).map_err(|e|e.to_string())?;
                let mut f=fs::OpenOptions::new().write(true).create_new(true).open(destination).map_err(|e|e.to_string())?;
                f.write_all(content).map_err(|e|e.to_string())?;
            }
            Ok(data.len())
        })();
        if result.is_err(){let _=fs::remove_dir_all(target);}
        result
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn export_is_exclusive_and_rejects_collision(){
        let root=std::env::temp_dir().join(format!("gitlite-export-{}",std::process::id()));
        let _=fs::remove_dir_all(&root);fs::create_dir_all(&root).unwrap();
        let repo=Repository::init(&root).unwrap();
        let blob=repo.write_blob(b"hello\n").unwrap();
        let id=repo.commit("ok",&BTreeMap::from([("src/file.txt".into(),blob.clone())])).unwrap();
        let out=root.join("out");
        assert_eq!(repo.export_commit(&id,&out).unwrap(),1);
        assert_eq!(fs::read(out.join("src/file.txt")).unwrap(),b"hello\n");
        assert!(repo.export_commit(&id,&out).is_err());
        let bad=repo.commit("collision",&BTreeMap::from([("a".into(),blob.clone()),("A/b".into(),blob)])).unwrap();
        let target=root.join("bad");
        assert!(repo.export_commit(&bad,&target).is_err());assert!(!target.exists());
        fs::remove_dir_all(root).unwrap();
    }
}
