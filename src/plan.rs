use crate::names::{self, Codec};
use anyhow::{Context, Result, ensure};
use encoding_rs::UTF_8;
use std::{collections::HashMap, fs::File, io::BufReader, path::PathBuf};
use zip::{CompressionMethod, ZipArchive};

pub type Archive = ZipArchive<BufReader<File>>;
pub struct Entry {
    pub index: usize,
    pub path: PathBuf,
    pub dir: bool,
    pub size: u64,
}
pub struct Plan {
    pub entries: Vec<Entry>,
    pub total: u64,
    pub codec: Codec,
    pub removed: usize,
    pub skipped: usize,
}

struct Item {
    index: usize,
    parts: Vec<String>,
    dir: bool,
    size: u64,
}

fn peel(items: &[Item], stem: &str) -> usize {
    let mut depth = 0;
    let first = &items[0].parts[0];
    loop {
        let mut root = None;
        for item in items {
            if item.parts.len() <= depth {
                continue;
            }
            if item.parts.len() == depth + 1 && !item.dir {
                return depth;
            }
            let name = &item.parts[depth];
            if root.is_some_and(|p| p != name) {
                return depth;
            }
            root = Some(name);
        }
        let Some(name) = root else { return depth };
        if !items.iter().any(|i| i.parts.len() > depth + 1) {
            return depth;
        }
        if depth > 0
            && names::key(name) != names::key(first)
            && names::key(name) != names::key(stem)
        {
            return depth;
        }
        depth += 1;
    }
}

// 목적지에 기록하기 전에 파일과 디렉터리의 충돌을 검사한다.
fn reserve(
    tree: &mut HashMap<(usize, String), (usize, bool, String)>,
    parts: &[String],
    dir: bool,
) -> Result<()> {
    let mut parent = 0;
    for (j, name) in parts.iter().enumerate() {
        let directory = dir || j + 1 < parts.len();
        let id = tree.len() + 1;
        let key = (parent, names::key(name));
        if let Some((prev, is_dir, original)) = tree.get(&key) {
            ensure!(
                directory && *is_dir && original == name,
                "경로 충돌 {name:?}"
            );
            parent = *prev;
        } else {
            tree.insert(key, (id, directory, name.clone()));
            parent = id;
        }
    }
    Ok(())
}

pub fn make(zip: &mut Archive, stem: &str, force: Option<Codec>, limit: u64) -> Result<Plan> {
    ensure!(zip.len() <= 100_000, "항목 수 제한 초과 (100,000)");
    zip.validate_header_consistency()
        .context("ZIP 헤더 불일치, 중복 이름 또는 겹치는 항목")?;
    let metadata = zip.metadata();
    let entries = (0..zip.len())
        .map(|i| metadata.entry(i))
        .collect::<zip::result::ZipResult<Vec<_>>>()?;
    let raw: Vec<_> = entries
        .iter()
        .filter(|e| e.flags().as_u16() & 0x800 == 0 && !e.name_raw().is_ascii())
        .map(|e| e.name_raw())
        .collect();
    let codec = names::detect(&raw, force)?;
    let mut items = Vec::new();
    let mut total = 0u64;
    let mut skipped = 0;
    for (index, e) in entries.iter().enumerate() {
        ensure!(!e.encrypted(), "암호화된 ZIP은 지원하지 않습니다");
        ensure!(
            !e.is_symlink()
                && matches!(
                    e.unix_mode().unwrap_or_default() & 0o170000,
                    0 | 0o100000 | 0o040000
                ),
            "링크 또는 특수 파일 발견"
        );
        let c = if e.flags().as_u16() & 0x800 != 0 {
            UTF_8
        } else {
            codec
        };
        let name = names::decode(c, e.name_raw())?;
        let parts = names::parts(&name)?;
        if names::ignored(&parts) {
            skipped += 1;
            continue;
        }
        let dir = e.is_dir() || name.ends_with('\\');
        ensure!(!dir || e.size() == 0, "디렉터리 데이터 발견");
        ensure!(
            matches!(
                e.compression(),
                CompressionMethod::Stored
                    | CompressionMethod::Deflated
                    | CompressionMethod::Deflate64
            ),
            "지원하지 않는 압축 방식 {:?}",
            e.compression()
        );
        total = total.checked_add(e.size()).context("크기 합계 초과")?;
        ensure!(total <= limit, "압축 해제 용량 제한 초과");
        items.push(Item {
            index,
            parts,
            dir,
            size: e.size(),
        });
    }
    ensure!(!items.is_empty(), "해제할 항목이 없습니다");
    let removed = peel(&items, stem);
    let mut tree = HashMap::new();
    let mut entries = Vec::new();
    for item in items {
        if item.parts.len() <= removed {
            continue;
        }
        let parts = &item.parts[removed..];
        reserve(&mut tree, parts, item.dir)?;
        entries.push(Entry {
            index: item.index,
            path: parts.iter().collect(),
            dir: item.dir,
            size: item.size,
        });
    }
    Ok(Plan {
        entries,
        total,
        codec,
        removed,
        skipped,
    })
}
