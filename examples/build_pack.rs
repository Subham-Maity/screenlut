//! Puts `.cube` tables into one filter pack.
//!
//! cargo run --release --example build_pack -- list.json filters.slpack
//!
//! The list is JSON: [{"table": "a.cube", "id": "...", "name": "...", "about": "...",
//! "clarity": 0.1, "vignette": 0.2, "grain": 0.1}]. Tables are looked up next to the list.

use screenlut::color::cube;
use screenlut::presets::pack::{build, Item};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Row {
    table: String,
    #[serde(flatten)]
    item: Item,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [list, out] = args.as_slice() else {
        return Err("usage: build_pack list.json filters.slpack".into());
    };
    let folder = Path::new(list).parent().unwrap_or(Path::new("."));
    let rows: Vec<Row> = serde_json::from_slice(&std::fs::read(list)?)?;
    let mut items = Vec::new();
    for row in rows {
        let lut = cube::parse(&std::fs::read_to_string(folder.join(&row.table))?)?;
        items.push((row.item, lut));
    }
    std::fs::write(out, build(&items))?;
    println!("{} filters written", items.len());
    Ok(())
}
