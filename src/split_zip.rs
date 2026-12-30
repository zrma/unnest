//! 분할 ZIP의 중앙 디렉터리만 단일 스트림 기준으로 다시 만든다.
//! 본문과 로컬 헤더는 그대로 두고 기존 ZIP 리더로 검증하고 해제한다.
use crate::volumes::Reader;
use anyhow::{Context, Result, ensure};
use std::io::{Read, Seek, SeekFrom};

fn field<const N: usize>(b: &[u8], i: usize) -> Result<[u8; N]> {
    Ok(b.get(i..i + N).context("잘린 ZIP 레코드")?.try_into()?)
}
fn word(b: &[u8], i: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(field(b, i)?))
}
fn long(b: &[u8], i: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(field(b, i)?))
}
fn wide(b: &[u8], i: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(field(b, i)?))
}

struct Directory {
    start: u64,
    size: u64,
    count: u64,
}

fn locate(input: &mut Reader) -> Result<Directory> {
    let base = input.len().saturating_sub(65557);
    input.seek(SeekFrom::Start(base))?;
    let mut buf = Vec::new();
    input.read_to_end(&mut buf)?;
    let i = buf
        .windows(22)
        .enumerate()
        .rev()
        .find_map(|(i, w)| {
            (w.starts_with(b"PK\x05\x06")
                && i + 22 + usize::from(u16::from_le_bytes([w[20], w[21]])) == buf.len())
            .then_some(i)
        })
        .context("ZIP 끝 레코드 누락")?;
    let end = base + i as u64;
    let e = &buf[i..];
    let mut locator = [0; 20];
    if end >= 20 {
        input.seek(SeekFrom::Start(end - 20))?;
        input.read_exact(&mut locator)?;
    }
    let (dir, limit) = if locator.starts_with(b"PK\x06\x07") {
        ensure!(
            long(&locator, 16)? as usize == input.disks(),
            "ZIP64 조각 수 불일치"
        );
        let pos = input.absolute(long(&locator, 4)?, wide(&locator, 8)?)?;
        ensure!(
            pos.checked_add(76) == Some(end),
            "지원하지 않는 ZIP64 끝 레코드"
        );
        input.seek(SeekFrom::Start(pos))?;
        let mut z = [0; 56];
        input.read_exact(&mut z)?;
        ensure!(
            z.starts_with(b"PK\x06\x06")
                && wide(&z, 4)? == 44
                && long(&z, 16)? == long(&locator, 4)?,
            "ZIP64 끝 레코드 오류"
        );
        (
            Directory {
                start: input.absolute(long(&z, 20)?, wide(&z, 48)?)?,
                size: wide(&z, 40)?,
                count: wide(&z, 32)?,
            },
            pos,
        )
    } else {
        ensure!(
            usize::from(word(e, 4)?) + 1 == input.disks(),
            "ZIP 조각 수 불일치"
        );
        (
            Directory {
                start: input.absolute(word(e, 6)?.into(), long(e, 16)?.into())?,
                size: long(e, 12)?.into(),
                count: word(e, 10)?.into(),
            },
            end,
        )
    };
    ensure!(
        dir.start.checked_add(dir.size) == Some(limit)
            && dir.size <= 64 << 20
            && dir.count <= 100_000,
        "분할 ZIP 중앙 디렉터리 오류 또는 제한 초과"
    );
    Ok(dir)
}

// ZIP64 확장 필드는 기본 필드가 최댓값인 항목만 순서대로 포함한다.
// 합친 뒤 위치가 4 GiB를 넘는 항목에는 64비트 위치를 새로 추가한다.
fn entry(input: &Reader, start: u64, b: &[u8], out: &mut Vec<u8>) -> Result<usize> {
    ensure!(b.starts_with(b"PK\x01\x02"), "ZIP 중앙 헤더 오류");
    let name_end = 46 + usize::from(word(b, 28)?);
    let extra_end = name_end + usize::from(word(b, 30)?);
    let end = extra_end + usize::from(word(b, 32)?);
    ensure!(end <= b.len(), "ZIP 항목 잘림");
    let disk = word(b, 34)?;
    let offset = long(b, 42)?;
    let sizes = 8 * (usize::from(long(b, 20)? == u32::MAX) + usize::from(long(b, 24)? == u32::MAX));
    let mut extra = &b[name_end..extra_end];
    let mut large = None;
    let mut rest = Vec::new();
    while !extra.is_empty() {
        let n = 4 + usize::from(word(extra, 2)?);
        let data = extra.get(..n).context("ZIP 확장 필드 잘림")?;
        if word(data, 0)? == 1 {
            ensure!(large.replace(&data[4..]).is_none(), "ZIP64 확장 필드 중복");
        } else {
            rest.extend_from_slice(data);
        }
        extra = &extra[n..];
    }
    let large = large.unwrap_or_default();
    let rel = if offset == u32::MAX {
        wide(large, sizes)?
    } else {
        offset.into()
    };
    let disk = if disk == u16::MAX {
        long(large, sizes + 8 * usize::from(offset == u32::MAX))?
    } else {
        disk.into()
    };
    let pos = input.absolute(disk, rel)?;
    ensure!(pos < start, "ZIP 본문 위치 오류");
    let mut z = large.get(..sizes).context("ZIP64 크기 누락")?.to_vec();
    if pos >= u32::MAX as u64 {
        z.extend(pos.to_le_bytes());
    }
    let at = out.len();
    out.extend(&b[..name_end]);
    if !z.is_empty() {
        out.extend(1u16.to_le_bytes());
        out.extend((z.len() as u16).to_le_bytes());
        out.extend(z);
    }
    out.extend(rest);
    let len = u16::try_from(out.len() - at - name_end)?;
    out[at + 30..at + 32].copy_from_slice(&len.to_le_bytes());
    out[at + 34..at + 36].fill(0);
    out[at + 42..at + 46].copy_from_slice(&u32::try_from(pos).unwrap_or(u32::MAX).to_le_bytes());
    out.extend(&b[extra_end..end]);
    Ok(end)
}

pub fn normalize(input: &mut Reader) -> Result<()> {
    let Directory { start, size, count } = locate(input)?;
    input.seek(SeekFrom::Start(start))?;
    let mut original = vec![0; size as usize];
    input.read_exact(&mut original)?;
    let mut remaining = original.as_slice();
    let mut out = Vec::with_capacity(original.len() + 98);
    for _ in 0..count {
        remaining = &remaining[entry(input, start, remaining, &mut out)?..];
    }
    ensure!(remaining.is_empty(), "ZIP 항목 수 불일치");
    let size = out.len() as u64;
    if count >= u16::MAX as u64 || start >= u32::MAX as u64 {
        out.extend(b"PK\x06\x06");
        out.extend(44u64.to_le_bytes());
        out.extend([45, 0, 45, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        for n in [count, count, size, start] {
            out.extend(n.to_le_bytes());
        }
        out.extend(b"PK\x06\x07");
        out.extend(0u32.to_le_bytes());
        out.extend(
            start
                .checked_add(size)
                .context("ZIP 위치 초과")?
                .to_le_bytes(),
        );
        out.extend(1u32.to_le_bytes());
    }
    let n = u16::try_from(count).unwrap_or(u16::MAX);
    out.extend(b"PK\x05\x06");
    out.extend(0u32.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((size as u32).to_le_bytes());
    out.extend(u32::try_from(start).unwrap_or(u32::MAX).to_le_bytes());
    out.extend([0, 0]);
    input.replace_tail(start, out)
}
