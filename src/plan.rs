use crate::archive::Member;
use crate::names::{self, Codec};
use anyhow::{Context, Result, ensure};
use encoding_rs::UTF_8;
use std::{collections::HashMap, path::PathBuf};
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

pub fn make(members: &[Member], stem: &str, force: Option<Codec>, limit: u64) -> Result<Plan> {
    let raw: Vec<_> = members
        .iter()
        .filter(|m| !m.unicode && !m.name.is_ascii())
        .map(|m| m.name.as_slice())
        .collect();
    let codec = names::detect(&raw, if raw.is_empty() { None } else { force })?;
    let mut items = Vec::new();
    let mut total = 0u64;
    let mut skipped = 0;
    let mut budget = limit;
    for (index, m) in members.iter().enumerate() {
        budget = budget
            .checked_sub(m.size)
            .context("압축 해제 용량 제한 초과")?;
        let name = names::decode(if m.unicode { UTF_8 } else { codec }, &m.name)?;
        let parts = names::parts(&name)?;
        let dir = m.dir || name.ends_with(['/', '\\']);
        ensure!(!dir || m.size == 0, "디렉터리 데이터 발견");
        if names::ignored(&parts) {
            skipped += 1;
            continue;
        }
        total += m.size;
        items.push(Item {
            index,
            parts,
            dir,
            size: m.size,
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
