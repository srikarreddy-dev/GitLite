use gitlite::textdiff::{diff,Edit};
use std::time::Instant;
fn main(){
    let a=(0..1000).map(|i|format!("line {i}\n")).collect::<String>();
    let b=(0..1000).map(|i|if i%20==0{format!("changed {i}\n")}else{format!("line {i}\n")}).collect::<String>();
    let start=Instant::now();
    let edits=diff(&a,&b).unwrap();
    let changed=edits.iter().filter(|e|!matches!(e,Edit::Equal(_))).count();
    assert_eq!(changed,100);
    println!("lines=1000 edit_ops={changed} elapsed_ms={:.3}",start.elapsed().as_secs_f64()*1000.);
}
