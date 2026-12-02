use std::{path::Path,time::Instant,process::Command};
fn main(){
 let d=Path::new("/tmp/w/bigrepo"); let _=std::fs::remove_dir_all(d);
 for i in 0..20000{ let p=d.join(format!("d{}",i%200)); std::fs::create_dir_all(&p).unwrap(); std::fs::write(p.join(format!("f{i}.txt")), format!("content {i}\n").repeat(20)).unwrap();}
 Command::new("git").args(["init","-q"]).current_dir(d).status().unwrap();
 let t=Instant::now(); let (tree,n)=gix_eval::capture_tree(d).unwrap(); println!("gix capture 20k files: {:?} n={n} {tree}",t.elapsed());
 let t=Instant::now(); let _=gix_eval::capture_tree(d).unwrap(); println!("gix again: {:?}",t.elapsed());
 let idx="/tmp/w/bigidx"; let _=std::fs::remove_file(idx);
 let t=Instant::now();
 Command::new("git").args(["add","-A"]).env("GIT_INDEX_FILE",idx).current_dir(d).status().unwrap();
 let o=Command::new("git").args(["write-tree"]).env("GIT_INDEX_FILE",idx).current_dir(d).output().unwrap();
 println!("git cli: {:?} {}",t.elapsed(),String::from_utf8_lossy(&o.stdout).trim());
}
