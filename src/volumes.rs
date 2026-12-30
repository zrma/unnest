//! 같은 디렉터리에 있는 조각을 숫자 순서로 묶고 하나의 읽기 전용 스트림으로 제공한다.
use crate::archive::{Format, identify};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    os::unix::fs::{FileExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Plain,
    Chunks,
    Zip,
    Rar,
    Part,
}

pub struct Set {
    pub format: Format,
    pub stem: String,
    kind: Kind,
    parts: Vec<(u32, PathBuf)>,
}

fn classify(path: &Path) -> Option<(Kind, Format, &str, u32)> {
    let name = path.file_name()?.to_str()?;
    let (prefix, ext) = name.rsplit_once('.')?;
    if prefix.is_empty() {
        return None;
    }
    let ext = ext.to_ascii_lowercase();
    if ext.len() >= 3 && ext.bytes().all(|b| b.is_ascii_digit()) {
        let (format, stem) = identify(Path::new(prefix))?;
        return Some((Kind::Chunks, format, stem, ext.parse().ok()?));
    }
    if ext.starts_with('z') && ext.len() >= 3 && ext[1..].bytes().all(|b| b.is_ascii_digit()) {
        let n = ext[1..].parse().ok()?;
        if n != u32::MAX {
            return Some((Kind::Zip, Format::Zip, prefix, n));
        }
    }
    if ext.len() == 3
        && ext.is_ascii()
        && (b'r'..=b'y').contains(&ext.as_bytes()[0])
        && ext[1..].bytes().all(|b| b.is_ascii_digit())
    {
        let n = u32::from(ext.as_bytes()[0] - b'r') * 100 + ext[1..].parse::<u32>().ok()?;
        return Some((Kind::Rar, Format::Rar, prefix, n + 2));
    }
    let (format, stem) = identify(path)?;
    match format {
        Format::Rar => {
            if let Some((base, part)) = stem.rsplit_once('.')
                && !base.is_empty()
                && let Some(num) = part.to_ascii_lowercase().strip_prefix("part")
                && !num.is_empty()
                && num.bytes().all(|b| b.is_ascii_digit())
            {
                return Some((Kind::Part, format, base, num.parse().ok()?));
            }
            Some((Kind::Rar, format, stem, 1))
        }
        Format::Zip => Some((Kind::Zip, format, stem, u32::MAX)),
        _ => Some((Kind::Plain, format, stem, 1)),
    }
}

pub fn scan(start: &Path, recursive: bool) -> Result<Vec<Set>> {
    let meta = fs::symlink_metadata(start)?;
    ensure!(
        meta.is_file() || meta.is_dir(),
        "일반 파일이나 폴더를 지정하세요"
    );
    let selected = meta.is_file().then(|| start.file_name().unwrap());
    let root = if selected.is_some() {
        start
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    } else {
        start
    };
    let mut dirs = vec![root.to_owned()];
    let mut result = Vec::new();
    while let Some(dir) = dirs.pop() {
        let mut groups = BTreeMap::new();
        for child in fs::read_dir(&dir).with_context(|| format!("폴더 읽기 실패 {dir:?}"))? {
            let child = child?;
            let ty = child.file_type()?;
            let name = child.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("._")
                || name.starts_with(".unnest-tmp-")
                || name.eq_ignore_ascii_case("__MACOSX")
            {
                continue;
            }
            if ty.is_dir() && recursive && selected.is_none() {
                dirs.push(child.path());
            }
            if !ty.is_file() {
                continue;
            }
            let path = child.path();
            let Some((kind, format, stem, number)) = classify(&path) else {
                continue;
            };
            let key = match kind {
                Kind::Plain => name.as_ref(),
                Kind::Chunks => name.rsplit_once('.').unwrap().0,
                _ => stem,
            };
            let set = groups
                .entry((kind, format, key.to_owned()))
                .or_insert_with(|| Set {
                    format,
                    stem: stem.to_owned(),
                    kind,
                    parts: vec![],
                });
            set.parts.push((number, path));
        }
        for mut set in groups.into_values() {
            if let Some(name) = selected
                && !set.parts.iter().any(|(_, p)| p.file_name() == Some(name))
            {
                continue;
            }
            set.parts.sort();
            // .s00 이후 확장자는 앞쪽 RAR 볼륨이 있을 때만 자동 인식한다.
            if selected.is_none() && set.kind == Kind::Rar && set.parts[0].0 >= 102 {
                continue;
            }
            result.push(set);
        }
    }
    result.sort_by(|a, b| a.first().cmp(b.first()));
    Ok(result)
}

impl Set {
    pub fn first(&self) -> &Path {
        &self.parts[0].1
    }
    pub fn len(&self) -> usize {
        self.parts.len()
    }
    pub fn open(&self) -> Result<Reader> {
        let mut end = 0u64;
        let mut files = Vec::new();
        for (i, (n, path)) in self.parts.iter().enumerate() {
            let expected = if self.kind == Kind::Zip && i + 1 == self.len() {
                ensure!(*n == u32::MAX, "분할 ZIP의 마지막 .zip 파일이 없습니다");
                u32::MAX
            } else {
                (i + 1) as u32
            };
            ensure!(
                *n == expected,
                "분할 번호 누락 또는 중복 (순서 {}, 파일 {path:?})",
                i + 1
            );
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(
                    (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
                )
                .open(path)
                .with_context(|| format!("조각 열기 실패 {path:?}"))?;
            let meta = file.metadata()?;
            ensure!(
                meta.is_file() && meta.len() > 0,
                "잘못되었거나 빈 파일 {path:?}"
            );
            files.push(Part {
                start: end,
                file: Arc::new(file),
                size: meta.len(),
            });
            end = end.checked_add(meta.len()).context("전체 파일 크기 초과")?;
        }
        let mut reader = Reader {
            files: files.into(),
            pos: 0,
            end,
            tail: None,
            rar_set: matches!(self.kind, Kind::Rar | Kind::Part),
        };
        if self.kind == Kind::Zip && self.len() > 1 {
            crate::split_zip::normalize(&mut reader)?;
        }
        if self.kind == Kind::Chunks && self.format == Format::Tar {
            reader.seek(SeekFrom::End(-1024))?;
            let mut footer = [0; 1024];
            reader.read_exact(&mut footer)?;
            ensure!(footer == [0; 1024], "분할 TAR 끝 표시 누락");
            reader.rewind()?;
        }
        Ok(reader)
    }
}

struct Part {
    start: u64,
    file: Arc<File>,
    size: u64,
}
#[derive(Clone)]
pub struct Reader {
    files: Arc<[Part]>,
    pos: u64,
    end: u64,
    tail: Option<Arc<[u8]>>,
    rar_set: bool,
}
impl Reader {
    pub fn disks(&self) -> usize {
        self.files.len()
    }
    pub fn len(&self) -> u64 {
        self.end
    }
    pub fn absolute(&self, disk: u32, offset: u64) -> Result<u64> {
        let part = self
            .files
            .get(disk as usize)
            .context("ZIP 조각 번호 범위 초과")?;
        ensure!(offset < part.size, "ZIP 조각 내부 위치 오류");
        Ok(part.start + offset)
    }
    pub fn replace_tail(&mut self, start: u64, data: Vec<u8>) -> Result<()> {
        self.end = start
            .checked_add(data.len() as u64)
            .context("ZIP 크기 초과")?;
        self.tail = Some(data.into());
        self.pos = 0;
        Ok(())
    }
    pub fn rar_volumes(self) -> Vec<Self> {
        if !self.rar_set || self.disks() == 1 {
            return vec![self];
        }
        self.files
            .iter()
            .map(|part| Self {
                files: vec![Part {
                    start: 0,
                    file: part.file.clone(),
                    size: part.size,
                }]
                .into(),
                pos: 0,
                end: part.size,
                tail: None,
                rar_set: false,
            })
            .collect()
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.end || buf.is_empty() {
            return Ok(0);
        }
        let boundary = self.end - self.tail.as_ref().map_or(0, |data| data.len() as u64);
        if let Some(tail) = &self.tail
            && self.pos >= boundary
        {
            let n = (&tail[(self.pos - boundary) as usize..]).read(buf)?;
            self.pos += n as u64;
            return Ok(n);
        }
        let i = self.files.partition_point(|part| part.start <= self.pos) - 1;
        let part = &self.files[i];
        let offset = self.pos - part.start;
        let count = (part.size - offset)
            .min(boundary - self.pos)
            .min(buf.len() as u64) as usize;
        let n = part.file.read_at(&mut buf[..count], offset)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "조각 읽기 중 파일이 잘렸습니다",
            ));
        }
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Reader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.pos = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.end.checked_add_signed(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "파일 위치 범위 초과"))?;
        Ok(self.pos)
    }
}
