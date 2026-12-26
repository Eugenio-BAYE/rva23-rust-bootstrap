// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Eugenio BAYE

use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

fn names(directory: &Path) -> Vec<String> {
    let mut all: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            format!("{} {}", entry.file_name().to_string_lossy(), kind.is_dir())
        })
        .collect();
    all.sort();
    all
}

fn main() -> std::io::Result<()> {
    let top = Path::new("some_directory");
    fs::create_dir_all(top.join("one/two"))?;
    for number in 0..300 {
        fs::write(top.join(format!("one/file{number}")), "x".repeat(number))?;
    }
    println!("{:?}", names(top));
    println!("{}", names(&top.join("one")).len());

    let file = top.join("one/file7");
    println!("{} {}", fs::metadata(&file)?.len(), file.exists());
    fs::rename(&file, top.join("moved"))?;
    println!("{} {}", file.exists(), top.join("moved").is_file());
    println!("{}", fs::copy(top.join("moved"), top.join("copy"))?);
    fs::hard_link(top.join("copy"), top.join("hard"))?;
    std::os::unix::fs::symlink("copy", top.join("link"))?;
    println!("{:?}", fs::read_link(top.join("link"))?);
    println!("{}", fs::symlink_metadata(top.join("link"))?.is_symlink());
    let whole = fs::canonicalize(top.join("link"))?;
    println!(
        "{}",
        whole == std::env::current_dir()?.join("some_directory/copy")
    );

    let mut changed = OpenOptions::new()
        .read(true)
        .write(true)
        .open(top.join("copy"))?;
    changed.set_len(3)?;
    changed.seek(SeekFrom::End(0))?;
    changed.write_all(b"end")?;
    changed.sync_all()?;
    println!("{}", fs::read_to_string(top.join("hard"))?);
    let mut rights = changed.metadata()?.permissions();
    rights.set_readonly(true);
    fs::set_permissions(top.join("copy"), rights)?;
    println!(
        "{}",
        fs::metadata(top.join("copy"))?.permissions().readonly()
    );

    println!("{:?}", fs::remove_dir(top).map_err(|e| e.kind()));
    println!("{:?}", fs::create_dir(top).map_err(|e| e.kind()));
    fs::remove_dir_all(top)?;
    println!("{}", top.exists());
    std::env::set_current_dir("/")?;
    println!(
        "{:?} {}",
        std::env::current_dir()?,
        std::env::temp_dir().is_dir()
    );
    Ok(())
}
