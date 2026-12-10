//! Dump a `.part.met` file using `lphant-ed2k`.
//!
//!     cargo run -p lphant-ed2k --example dump_met -- path/to/001.part.met

use std::io::BufReader;

use lphant_ed2k::PartFile;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: dump_met <file.part.met>");

    let file = std::fs::File::open(&path).expect("open .met");
    let mut reader = BufReader::new(file);
    let part = PartFile::read(&mut reader).expect("parse .met");

    println!("format      : {:?}", part.format);
    println!("date        : {}", part.date);
    println!("name        : {:?}", part.file_name());
    println!("size        : {:?}", part.file_size());
    println!("transferred : {:?}", part.transferred());
    println!("chunks      : {}", part.chunk_count());
    println!("crumbs      : {}", part.crumb_hashes.len());
    println!("file hash   : {}", hex(&part.file_hash));
    for (index, hash) in part.chunk_hashes.iter().enumerate() {
        println!("chunk {index:>4}   : {}", hex(hash));
    }
    println!("tags        : {}", part.tags.len());
    for tag in &part.tags {
        println!("  {:?} = {:?}", tag.id, tag.value);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
