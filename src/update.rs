use anyhow::{Context, Result, bail, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, Metadata, Permissions},
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const RELEASES: &str = "https://github.com/zrma/unnest/releases";
const ASSET: &str = "unnest-linux-x86_64";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(clap::Args)]
pub struct Options {
    /// 설치할 정식 버전 (예: v0.2.0). 생략하면 최신 버전
    #[arg(long, value_parser = parse_version)]
    version: Option<Version>,
    /// 버전만 확인하고 설치하지 않음
    #[arg(short = 'n', long)]
    dry_run: bool,
}

fn parse_version(tag: &str) -> Result<Version> {
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag))?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "정식 버전만 지원합니다"
    );
    Ok(version)
}

fn client(redirects: u32) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(redirects)
        .timeout_global(Some(Duration::from_secs(90)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .user_agent(concat!("unnest/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn latest() -> Result<Version> {
    // 최신 태그를 한 번만 확인한 후 두 파일 모두 같은 버전으로 고정한다.
    let res = client(0).get(format!("{RELEASES}/latest")).call()?;
    ensure!(res.status().is_redirection(), "최신 릴리스 응답 오류");
    let tag = res
        .headers()
        .get("location")
        .context("릴리스 주소 누락")?
        .to_str()?
        .strip_prefix(&format!("{RELEASES}/tag/v"))
        .context("릴리스 주소 오류")?;
    parse_version(tag)
}

fn download(agent: &ureq::Agent, version: &Version, name: &str, limit: u64) -> Result<Vec<u8>> {
    let mut response = agent
        .get(format!("{RELEASES}/download/v{version}/{name}"))
        .call()
        .with_context(|| format!("v{version} {name} 다운로드 실패"))?;
    ensure!(response.status() == 200, "다운로드 응답 오류");
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

fn checksum(manifest: &[u8]) -> Result<&str> {
    let mut matches = std::str::from_utf8(manifest)?.lines().filter_map(|line| {
        let mut fields = line.split_ascii_whitespace();
        let hash = fields.next()?;
        (fields.next()? == ASSET && fields.next().is_none()).then_some(hash)
    });
    let hash = matches.next().context("실행 파일의 SHA256 누락")?;
    ensure!(
        matches.next().is_none() && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "SHA256 형식 오류 또는 중복"
    );
    Ok(hash)
}

fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn probe(path: &Path, version: &Version) -> Result<()> {
    let mut child = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("새 실행 파일 시작 실패")?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("새 실행 파일 응답 시간 초과");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let result = child.wait_with_output()?;
    ensure!(
        result.status.success() && result.stdout == format!("unnest {version}\n").as_bytes(),
        "실행 검사 실패 또는 버전 불일치"
    );
    Ok(())
}

fn install(path: &Path, old: &Metadata, version: &Version, data: &[u8], hash: &str) -> Result<()> {
    ensure!(sha256(data).eq_ignore_ascii_case(hash), "SHA256 불일치");
    let parent = path.parent().context("설치 폴더 확인 실패")?;
    let mut file = tempfile::Builder::new()
        .prefix(".unnest-update-")
        .tempfile_in(parent)?;
    file.write_all(data)?;
    file.as_file()
        .set_permissions(Permissions::from_mode(old.mode() & 0o755))?;
    file.as_file().sync_all()?;
    // Linux에서 실행하기 전에 쓰기 핸들을 닫는다.
    let temp = file.into_temp_path();
    probe(&temp, version)?;
    let current = fs::symlink_metadata(path)?;
    ensure!(
        current.dev() == old.dev() && current.ino() == old.ino(),
        "설치 파일이 변경되어 중단합니다"
    );
    temp.persist(path).context("실행 파일 교체 실패")?;
    Ok(())
}

pub fn run(options: Options) -> Result<()> {
    let current = Version::parse(CURRENT)?;
    let target = match options.version {
        Some(version) => {
            ensure!(version >= current, "이전 버전으로 자동 교체할 수 없습니다");
            version
        }
        None => latest().context("GitHub 최신 버전 확인 실패")?,
    };
    println!("현재 버전 v{current} | 대상 버전 v{target}");
    if target <= current {
        println!("업데이트할 새 버전이 없습니다.");
        return Ok(());
    }
    let agent = client(5);
    let manifest = download(&agent, &target, "SHA256SUMS", 64 * 1024)?;
    let hash = checksum(&manifest)?;
    if options.dry_run {
        println!("업데이트 가능 v{current} → v{target}");
        return Ok(());
    }
    ensure!(
        cfg!(all(target_os = "linux", target_arch = "x86_64")),
        "Linux x86_64에서만 설치할 수 있습니다"
    );
    let path = std::env::current_exe()?;
    let old = fs::symlink_metadata(&path)?;
    ensure!(
        old.is_file()
            && old.uid() == rustix::process::geteuid().as_raw()
            && old.mode() & 0o6000 == 0,
        "본인 소유의 일반 실행 파일만 교체할 수 있습니다"
    );
    println!("{ASSET} 다운로드 중…");
    let binary = download(&agent, &target, ASSET, 32 * 1024 * 1024)?;
    install(&path, &old, &target, &binary, hash)?;
    println!("SHA256 및 실행 검증 통과. 업데이트 완료 v{current} → v{target}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_tags_only() {
        for bad in [
            "latest",
            "v1.2",
            "v0.2.0-rc.1",
            "0.2.0+local",
            "v1.2.3/other",
        ] {
            assert!(parse_version(bad).is_err());
        }
        assert!(parse_version("v0.10.0").unwrap() > parse_version("0.9.0").unwrap());
    }

    #[test]
    fn require_unique_exact_asset() {
        let hash = sha256(b"abc");
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let line = format!("{hash}  {ASSET}\n");
        assert_eq!(checksum(line.as_bytes()).unwrap(), hash);
        assert!(checksum(line.repeat(2).as_bytes()).is_err());
        assert!(checksum(format!("{hash}  {ASSET}.bak").as_bytes()).is_err());
        assert!(checksum(format!("bad  {ASSET}").as_bytes()).is_err());
    }

    #[test]
    fn replace_only_after_verified_probe() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("실행 파일");
        fs::write(&path, b"old")?;
        fs::set_permissions(&path, Permissions::from_mode(0o750))?;
        let old = fs::metadata(&path)?;
        let version = Version::new(1, 2, 3);
        let good = b"#!/bin/sh\necho unnest 1.2.3\n";
        let wrong = b"#!/bin/sh\necho unnest 1.2.4\n";
        for (bytes, hash) in [
            (good.as_slice(), sha256(b"broken")),
            (wrong.as_slice(), sha256(wrong)),
            (b"broken".as_slice(), sha256(b"broken")),
        ] {
            assert!(install(&path, &old, &version, bytes, &hash).is_err());
            assert_eq!(fs::read(&path)?, b"old");
            assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        }
        install(&path, &old, &version, good, &sha256(good))?;
        assert_eq!(fs::read(&path)?, good);
        assert_eq!(fs::metadata(&path)?.mode() & 0o777, 0o750);
        assert!(install(&path, &old, &version, good, &sha256(good)).is_err());
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }
}
