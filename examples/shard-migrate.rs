//! Move an FsStore data directory from flat paths to sharded paths.
//!
//! Usage:
//!
//! ```text
//! cargo run --example shard-migrate -- <store-root> <depth> [--dry-run]
//! ```
//!
//! The store must be stopped before running this tool. PostgreSQL metadata does
//! not change because it stores hashes, not paths.

use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

const SUFFIXES: [&str; 4] = ["data", "obao4", "sizes4", "bitfield"];

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(
        args.next()
            .ok_or("usage: shard-migrate <store-root> <depth> [--dry-run]")?,
    );
    let depth: u8 = args
        .next()
        .ok_or("missing shard depth")?
        .parse()
        .map_err(|_| "shard depth must be an integer")?;
    if depth > 16 {
        return Err("shard depth must be 0..=16".into());
    }
    let dry_run = args.any(|arg| arg == "--dry-run");
    let data = root.join("data");

    if !data.is_dir() {
        return Err(format!("data directory does not exist: {}", data.display()).into());
    }
    if depth == 0 {
        return Err("depth 0 is already the flat layout; nothing to migrate".into());
    }

    let mut moved = 0_u64;
    let mut skipped = 0_u64;

    for entry in fs::read_dir(&data)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let file_name = entry.file_name();
        let Some((hash, suffix)) = split_hash_name(&file_name) else {
            skipped += 1;
            continue;
        };
        if !SUFFIXES.contains(&suffix) {
            skipped += 1;
            continue;
        }

        let target = sharded_path(&data, hash, suffix, depth);
        if target.exists() {
            skipped += 1;
            continue;
        }

        if dry_run {
            if moved < 20 {
                println!("{} -> {}", path.display(), target.display());
            }
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&path, &target)?;
        }

        moved += 1;
        if moved % 10_000 == 0 {
            eprintln!("moved {moved} files");
        }
    }

    println!("moved={moved} skipped={skipped} dry_run={dry_run}");
    Ok(())
}

fn split_hash_name(name: &OsStr) -> Option<(&str, &str)> {
    let name = name.to_str()?;
    let (hash, suffix) = name.rsplit_once('.')?;
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((hash, suffix))
}

fn sharded_path(data: &Path, hash: &str, suffix: &str, depth: u8) -> PathBuf {
    let mut path = data.to_path_buf();
    for level in 0..depth as usize {
        let start = level * 2;
        path.push(&hash[start..start + 2]);
    }
    path.push(format!("{hash}.{suffix}"));
    path
}
