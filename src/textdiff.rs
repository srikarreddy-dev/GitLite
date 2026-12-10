//! Bounded LCS-based UTF-8 line diff. Preserves line terminators.
#[derive(Debug,PartialEq,Eq)]
pub enum Edit { Equal(String), Delete(String), Insert(String) }

pub fn diff(old:&str,new:&str)->Result<Vec<Edit>,String>{
    if old.len()>1024*1024||new.len()>1024*1024{return Err("text exceeds 1 MiB".into())}
    let a:Vec<_>=old.split_inclusive('\n').collect();
    let b:Vec<_>=new.split_inclusive('\n').collect();
    let width=b.len()+1;
    let cells=(a.len()+1).checked_mul(width).ok_or("diff size overflow")?;
    if cells>4_000_000{return Err("LCS cell budget exceeded".into())}
    let mut dp=vec![0u32;cells];
    for i in (0..a.len()).rev(){
        for j in (0..b.len()).rev(){
            dp[i*width+j]=if a[i]==b[j]{1+dp[(i+1)*width+j+1]}else{dp[(i+1)*width+j].max(dp[i*width+j+1])};
        }
    }
    let(mut i,mut j)=(0,0);
    let mut edits=Vec::new();
    while i<a.len()||j<b.len(){
        if i<a.len()&&j<b.len()&&a[i]==b[j]{edits.push(Edit::Equal(a[i].into()));i+=1;j+=1;}
        else if i<a.len()&&(j==b.len()||dp[(i+1)*width+j]>=dp[i*width+j+1]){edits.push(Edit::Delete(a[i].into()));i+=1;}
        else{edits.push(Edit::Insert(b[j].into()));j+=1;}
    }
    Ok(edits)
}
impl crate::Repository{
    pub fn diff_text(&self,old:&str,new:&str,path:&str)->Result<Vec<Edit>,String>{
        crate::index::validate_path(path)?;
        let a=self.snapshot_files(old)?;
        let b=self.snapshot_files(new)?;
        let read=|id:Option<&String>|->Result<String,String>{
            match id{
                None=>Ok(String::new()),
                Some(id)=>String::from_utf8(self.read_object(id)?.data).map_err(|_|"binary or invalid UTF-8 file".into()),
            }
        };
        diff(&read(a.get(path))?,&read(b.get(path))?)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_reconstruction(){
        let old="a\nb\nlast";
        let new="a\nc\nlast\n";
        let edits=diff(old,new).unwrap();
        let reconstruct_old:String=edits.iter().filter_map(|e|match e{Edit::Equal(s)|Edit::Delete(s)=>Some(s.as_str()),_=>None}).collect();
        let reconstruct_new:String=edits.iter().filter_map(|e|match e{Edit::Equal(s)|Edit::Insert(s)=>Some(s.as_str()),_=>None}).collect();
        assert_eq!(reconstruct_old,old);assert_eq!(reconstruct_new,new);
        assert_eq!(diff("","").unwrap(),vec![]);
        assert!(diff(&"x\n".repeat(3000),&"y\n".repeat(3000)).is_err());
    }
}
