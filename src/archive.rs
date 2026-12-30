//! 형식별 목록 조회와 순차 디코딩. 실제 저장 경로는 공통 계획에서만 결정한다.
use anyhow::{Context, Result, ensure};
use flate2::read::MultiGzDecoder;
use std::{
    collections::HashMap,
    io::{self, BufReader, Read, Seek, Write},
    path::Path,
};
use zip::CompressionMethod;

const MAX_ENTRIES: usize = 100_000;
const MEMORY: u64 = 256 << 20;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    Zip,
    Seven,
    Rar,
    Tar,
    TarGz,
    Gzip,
}

pub fn identify(path: &Path) -> Option<(Format, &str)> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    for (suffix, format) in [
        (".tar.gz", Format::TarGz),
        (".tgz", Format::TarGz),
        (".gz", Format::Gzip),
        (".tar", Format::Tar),
        (".7z", Format::Seven),
        (".rar", Format::Rar),
        (".zip", Format::Zip),
    ] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            return Some((format, &name[..name.len() - suffix.len()]));
        }
    }
    None
}

#[derive(PartialEq)]
pub struct Member {
    pub name: Vec<u8>,
    pub unicode: bool,
    pub dir: bool,
    pub size: u64,
}
type Input = BufReader<crate::volumes::Reader>;
pub enum Source {
    Zip(zip::ZipArchive<Input>),
    Seven(Box<sevenz_rust2::ArchiveReader<Input>>),
    Rar(Vec<rars::Archive>),
    Tar(Input, bool),
    Gzip(Input),
}

fn rar_options(limit: u64, password: Option<&str>) -> rars::ArchiveReadOptions<'_> {
    rars::ArchiveReadOptions::with_optional_password(password.map(str::as_bytes))
        .with_max_header_count(MAX_ENTRIES as u64 + 8)
        .with_max_header_bytes(64 << 20)
        .with_max_reader_workspace_bytes(MEMORY)
        .with_max_rar50_dictionary_bytes(MEMORY)
        .with_max_rar50_buffered_member_bytes(MEMORY)
        .with_max_total_output_bytes(limit)
        .with_strict_member_sizes(true)
}

fn tar_visit(
    input: &mut Input,
    gzip: bool,
    limit: u64,
    mut visit: impl FnMut(Member, &mut dyn Read) -> Result<()>,
) -> Result<()> {
    input.rewind()?;
    let stream: Box<dyn Read + '_> = if gzip {
        Box::new(MultiGzDecoder::new(input))
    } else {
        Box::new(input)
    };
    // 데이터 외에도 헤더와 패딩을 포함한 전체 스트림에 한도를 둔다.
    let mut archive = tar::Archive::new(stream.take(limit + MEMORY));
    let mut left = limit;
    for (i, entry) in archive.entries()?.enumerate() {
        ensure!(i < MAX_ENTRIES, "TAR 항목 수 제한 초과");
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        ensure!(kind.is_dir() || kind.is_file(), "TAR 링크 또는 특수 항목");
        let size = entry.size();
        left = left.checked_sub(size).context("TAR 해제 크기 초과")?;
        let raw = entry.path_bytes();
        let mut name = raw.as_ref();
        while let Some(rest) = name.strip_prefix(b"./") {
            name = rest;
        }
        if kind.is_dir()
            && size == 0
            && (name == b"." || (name.is_empty() && raw.starts_with(b"./")))
        {
            continue;
        }
        let member = Member {
            name: name.to_vec(),
            unicode: false,
            dir: kind.is_dir(),
            size,
        };
        visit(member, &mut entry)?;
    }
    // TAR 끝 표시 뒤의 gzip 트레일러까지 읽어 손상과 CRC 오류를 확인한다.
    let mut tail = archive.into_inner();
    let mut buf = [0; 8192];
    loop {
        let n = tail.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(
            buf[..n].iter().all(|b| *b == 0),
            "TAR 끝에 추가 데이터 발견"
        );
    }
    ensure!(tail.limit() > 0, "TAR 스트림 한도 초과");
    Ok(())
}

pub fn needs_password(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<sevenz_rust2::Error>(),
        Some(sevenz_rust2::Error::PasswordRequired)
    ) || error
        .downcast_ref::<rars::Error>()
        .is_some_and(|e| e.kind() == rars::ErrorKind::PasswordRequired)
}

impl Source {
    pub fn open(
        format: Format,
        file: crate::volumes::Reader,
        stem: &str,
        limit: u64,
        password: Option<&str>,
    ) -> Result<(Self, Vec<Member>, bool)> {
        let mut encrypted = false;
        let mut input = BufReader::with_capacity(128 * 1024, file);
        let mut members = Vec::new();
        let source = match format {
            Format::Zip => {
                let mut zip = zip::ZipArchive::new(input)?;
                ensure!(zip.len() <= MAX_ENTRIES, "ZIP 항목 수 제한 초과");
                zip.validate_header_consistency()
                    .context("ZIP 헤더 불일치 또는 중복")?;
                let meta = zip.metadata();
                for i in 0..zip.len() {
                    let e = meta.entry(i)?;
                    encrypted |= e.encrypted();
                    ensure!(
                        !e.is_symlink()
                            && matches!(
                                e.unix_mode().unwrap_or_default() & 0o170000,
                                0 | 0o100000 | 0o040000
                            ),
                        "ZIP 링크 또는 특수 파일"
                    );
                    ensure!(
                        matches!(
                            e.compression(),
                            CompressionMethod::Stored
                                | CompressionMethod::Deflated
                                | CompressionMethod::Deflate64
                        ),
                        "지원하지 않는 ZIP 압축 방식"
                    );
                    members.push(Member {
                        name: e.name_raw().to_vec(),
                        unicode: e.flags().as_u16() & 0x800 != 0,
                        dir: e.is_dir(),
                        size: e.size(),
                    });
                }
                Self::Zip(zip)
            }
            Format::Seven => {
                let mut seven = sevenz_rust2::ArchiveReader::new_with_memory_limit(
                    input,
                    password
                        .map_or_else(sevenz_rust2::Password::empty, sevenz_rust2::Password::from),
                    (MEMORY / 1024) as usize,
                )?;
                seven.set_thread_count(1);
                let archive = seven.archive();
                ensure!(archive.files.len() <= MAX_ENTRIES, "7z 항목 수 제한 초과");
                for (i, e) in archive.files.iter().enumerate() {
                    encrypted |= archive.is_file_encrypted(i);
                    ensure!(!e.is_anti_item, "삭제 항목이 있는 7z");
                    let attr = e.windows_attributes;
                    ensure!(
                        attr & 0x400 == 0
                            && matches!((attr >> 16) & 0o170000, 0 | 0o040000 | 0o100000),
                        "7z 링크 또는 특수 파일"
                    );
                    members.push(Member {
                        name: e.name.as_bytes().to_vec(),
                        unicode: true,
                        dir: e.is_directory,
                        size: e.size,
                    });
                }
                Self::Seven(Box::new(seven))
            }
            Format::Rar => {
                let parts = input.into_inner().rar_volumes();
                let count = parts.len();
                let mut archives = Vec::with_capacity(count);
                let mut fragments = 0;
                for (i, part) in parts.into_iter().enumerate() {
                    let rar = rars::ArchiveReader::read_reader_with_options(
                        BufReader::with_capacity(128 * 1024, part),
                        rar_options(limit, password),
                    )?;
                    ensure!(count == 1 || rar.is_volume(), "분할 RAR 형식 불일치");
                    fragments += rar.member_refs().count();
                    ensure!(fragments < MAX_ENTRIES + count, "RAR 항목 수 제한 초과");
                    if rar.is_volume() {
                        if let Some(index) = rar.volume_index() {
                            ensure!(index == i as u64, "RAR 조각 번호 불일치");
                        }
                        ensure!(
                            i != 0 || rar.is_first_volume() != Some(false),
                            "RAR 첫 조각 누락"
                        );
                        if let Some(more) = rar.has_next_volume() {
                            ensure!(
                                more == (i + 1 < count),
                                "RAR 마지막 조각 누락 또는 잘못된 순서"
                            );
                        }
                    }
                    archives.push(rar);
                }
                for entry in rars::volume_members(&archives)? {
                    let unicode = entry.name_is_unicode();
                    let m = entry.meta;
                    encrypted |= m.is_encrypted;
                    ensure!(
                        !m.is_split_after && !m.is_split_before,
                        "RAR 항목 조각 누락"
                    );
                    ensure!(
                        !m.is_redirection
                            && matches!(m.file_attr & 0o170000, 0 | 0o040000 | 0o100000),
                        "RAR 링크 또는 특수 파일"
                    );
                    members.push(Member {
                        name: m.name,
                        unicode,
                        dir: m.is_directory,
                        size: m.unpacked_size,
                    });
                }
                Self::Rar(archives)
            }
            Format::Tar | Format::TarGz => {
                let gzip = format == Format::TarGz;
                tar_visit(&mut input, gzip, limit, |m, _| {
                    members.push(m);
                    Ok(())
                })?;
                Self::Tar(input, gzip)
            }
            Format::Gzip => {
                // ISIZE는 32비트이며 여러 gzip 멤버가 이어질 수 있다.
                let size = io::copy(
                    &mut MultiGzDecoder::new(&mut input).take(limit + 1),
                    &mut io::sink(),
                )?;
                ensure!(size <= limit, "GZ 해제 크기 초과");
                input.rewind()?;
                members.push(Member {
                    name: stem.as_bytes().to_vec(),
                    unicode: true,
                    dir: false,
                    size,
                });
                Self::Gzip(input)
            }
        };
        ensure!(members.len() <= MAX_ENTRIES, "항목 수 제한 초과");
        Ok((source, members, encrypted))
    }

    pub fn extract(
        &mut self,
        members: &[Member],
        limit: u64,
        password: Option<&str>,
        mut open: impl FnMut(usize) -> io::Result<Box<dyn Write>>,
    ) -> Result<()> {
        let mut buffer = vec![0; 256 * 1024];
        let mut copy = |reader: &mut dyn Read, mut out: Box<dyn Write>| -> io::Result<()> {
            loop {
                let n = reader.read(&mut buffer)?;
                if n == 0 {
                    return out.flush();
                }
                out.write_all(&buffer[..n])?;
            }
        };
        match self {
            Self::Zip(zip) => {
                for (i, m) in members.iter().enumerate() {
                    if !m.dir {
                        let mut entry = if zip.by_index_data(i)?.encrypted() {
                            zip.by_index_decrypt(i, password.context("ZIP 암호 누락")?.as_bytes())?
                        } else {
                            zip.by_index(i)?
                        };
                        copy(&mut entry, open(i)?)?;
                    }
                }
            }
            Self::Seven(seven) => {
                // Solid 블록과 빈 파일은 헤더 순서와 다른 순서로 전달될 수 있다.
                let mut index = by_name(members)?;
                seven.for_each_entries(|e, reader| {
                    if !e.is_directory {
                        copy(reader, open(lookup(&mut index, e.name.as_bytes())?)?)?;
                    }
                    Ok(true)
                })?;
                ensure!(index.is_empty(), "7z 항목 누락");
            }
            Self::Rar(rar) => {
                let mut index = by_name(members)?;
                rars::extract_volumes_to_with_options(rar, rar_options(limit, password), |e| {
                    if e.is_directory {
                        return Ok(Box::new(io::sink()));
                    }
                    Ok(open(lookup(&mut index, &e.name)?)?)
                })?;
                ensure!(index.is_empty(), "RAR 항목 누락");
            }
            Self::Tar(input, gzip) => {
                let mut i = 0;
                tar_visit(input, *gzip, limit, |member, reader| {
                    ensure!(members.get(i) == Some(&member), "TAR 항목 변경");
                    if !member.dir {
                        copy(reader, open(i)?)?;
                    }
                    i += 1;
                    Ok(())
                })?;
                ensure!(i == members.len(), "TAR 항목 누락");
            }
            Self::Gzip(input) => copy(&mut MultiGzDecoder::new(input), open(0)?)?,
        }
        Ok(())
    }
}

fn by_name(members: &[Member]) -> Result<HashMap<&[u8], usize>> {
    let mut map = HashMap::new();
    for (i, m) in members.iter().enumerate().filter(|(_, m)| !m.dir) {
        ensure!(map.insert(m.name.as_slice(), i).is_none(), "중복된 파일명");
    }
    Ok(map)
}
fn lookup(map: &mut HashMap<&[u8], usize>, name: &[u8]) -> io::Result<usize> {
    map.remove(name)
        .ok_or_else(|| io::Error::other("잘못된 압축 항목"))
}
