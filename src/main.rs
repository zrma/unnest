mod names;
mod plan;
mod update;
use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use rustix::fs::{CWD, RenameFlags, renameat_with, statvfs};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufReader, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};
use unicode_normalization::UnicodeNormalization;

const GIB: u64 = 1 << 30;

#[derive(Parser)]
#[command(
    version,
    args_conflicts_with_subcommands = true,
    about = "ZIP을 원본 옆에 압축 파일명으로 정리합니다. 기존 결과는 건드리지 않습니다."
)]
struct Args {
    #[command(subcommand)]
    command: Option<Action>,
    /// ZIP 하나 또는 ZIP이 있는 폴더
    #[arg(default_value = ".")]
    path: PathBuf,
    /// 출력 파일을 만들지 않고 이름과 구조 확인
    #[arg(short = 'n', long)]
    dry_run: bool,
    /// UTF-8 표시가 없는 파일명의 문자셋 (auto, utf-8, cp949, cp932, gbk, big5)
    #[arg(short,long,default_value="auto",value_parser=names::parse)]
    encoding: names::Selection,
    /// 하위 폴더의 ZIP도 검색 (심볼릭 링크 제외)
    #[arg(short, long)]
    recursive: bool,
    /// ZIP 하나당 최대 해제 크기 (GiB)
    #[arg(long,default_value_t=64,value_parser=clap::value_parser!(u64).range(1..=1048576))]
    max_gib: u64,
    /// 전체 출력 경로 표시
    #[arg(short, long)]
    verbose: bool,
}

#[derive(clap::Subcommand)]
enum Action {
    /// GitHub Releases에서 현재 실행 파일 업데이트
    Update(update::Options),
}

fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("zip"))
}

fn scan(args: &Args) -> Result<Vec<PathBuf>> {
    let start = &args.path;
    let meta = fs::symlink_metadata(start)?;
    if meta.is_file() && is_zip(start) {
        return Ok(vec![start.clone()]);
    }
    ensure!(meta.is_dir(), "일반 ZIP 파일 또는 디렉터리를 지정하세요");
    let mut dirs = vec![start.clone()];
    let mut archives = Vec::new();
    while let Some(dir) = dirs.pop() {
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
            if ty.is_dir() && args.recursive {
                dirs.push(child.path())
            }
            if ty.is_file() && is_zip(&child.path()) {
                archives.push(child.path())
            }
        }
    }
    archives.sort();
    Ok(archives)
}

fn unpack(zip: &mut plan::Archive, plan: &plan::Plan, out: &Path) -> Result<()> {
    let parent = out.parent().context("상위 경로 없음")?;
    let stat = statvfs(parent)?;
    let free = stat.f_bavail.saturating_mul(stat.f_frsize);
    ensure!(
        free >= plan.total + 256 * 1024 * 1024,
        "공간 부족 (여유 256MiB 필요)"
    );
    let temp = tempfile::Builder::new()
        .prefix(".unnest-tmp-")
        .tempdir_in(parent)?;
    let mut buffer = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let mut last = Instant::now();
    for entry in &plan.entries {
        let path = temp.path().join(&entry.path);
        if entry.dir {
            fs::create_dir_all(path)?;
            continue;
        }
        fs::create_dir_all(path.parent().context("경로 오류")?)?;
        let mut input = zip.by_index(entry.index)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        let mut remaining = entry.size;
        loop {
            let n = input
                .read(&mut buffer)
                .with_context(|| format!("압축 데이터 또는 CRC 오류 {:?}", entry.path))?;
            if n == 0 {
                break;
            }
            ensure!(n as u64 <= remaining, "실제 해제 크기 초과");
            file.write_all(&buffer[..n])?;
            remaining -= n as u64;
            done += n as u64;
            if last.elapsed() >= Duration::from_secs(2) {
                eprintln!(
                    "  {:3}%  {} / {} MiB",
                    done * 100 / plan.total.max(1),
                    done >> 20,
                    plan.total >> 20
                );
                last = Instant::now();
            }
        }
        ensure!(remaining == 0, "파일 크기 불일치 {:?}", entry.path);
    }
    // 실행 중 목적지가 생겨도 기존 폴더를 대체하지 않는다.
    renameat_with(CWD, temp.path(), CWD, out, RenameFlags::NOREPLACE)
        .context("결과 폴더 확정 실패 (이름 충돌 또는 파일시스템 지원 확인)")?;
    let _ = temp.keep();
    Ok(())
}

fn run_one(path: &Path, args: &Args) -> Result<bool> {
    let stem: String = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("ZIP 이름이 UTF-8이 아닙니다")?
        .nfc()
        .collect();
    ensure!(
        names::parts(&stem)?.len() == 1 && !stem.contains(['/', '\\']),
        "잘못된 ZIP 이름"
    );
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let out = parent.join(&stem);
    match fs::symlink_metadata(&out) {
        Ok(_) => {
            println!("  건너뜀 · 이미 존재 {out:?}");
            return Ok(false);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let source = File::open(path)?;
    let mut zip = plan::Archive::new(BufReader::with_capacity(128 * 1024, source))?;
    let plan = plan::make(&mut zip, &stem, args.encoding, args.max_gib * GIB)?;
    println!(
        "  → {out:?} | {} | {}개 항목 | {:.2} MiB | 상위 폴더 {}단계 제거 | 메타데이터 {}개 제외",
        names::label(plan.codec),
        plan.entries.len(),
        plan.total as f64 / (1 << 20) as f64,
        plan.removed,
        plan.skipped
    );
    if args.verbose || args.dry_run {
        let max = if args.verbose { usize::MAX } else { 10 };
        for entry in plan.entries.iter().take(max) {
            println!("    {:?}", out.join(&entry.path))
        }
        if plan.entries.len() > max {
            println!(
                "    … 나머지 {}개 (--verbose로 전체 표시)",
                plan.entries.len() - max
            )
        }
    }
    if !args.dry_run {
        unpack(&mut zip, &plan, &out)?;
        println!("  100% 완료")
    }
    Ok(true)
}

fn run() -> Result<ExitCode> {
    let args = Args::parse();
    if let Some(Action::Update(options)) = args.command {
        update::run(options)?;
        return Ok(ExitCode::SUCCESS);
    }
    let archives = scan(&args)?;
    if archives.is_empty() {
        bail!("ZIP 파일이 없습니다")
    }
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);
    for (index, path) in archives.iter().enumerate() {
        println!("[{}/{}] {:?}", index + 1, archives.len(), path);
        match run_one(path, &args) {
            Ok(true) => ok += 1,
            Ok(false) => skipped += 1,
            Err(e) => {
                failed += 1;
                eprintln!("  실패 {path:?} — {e:#}")
            }
        }
    }
    println!(
        "{} {ok}건, 건너뜀 {skipped}건, 실패 {failed}건",
        if args.dry_run {
            "미리보기"
        } else {
            "완료"
        }
    );
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("오류 {e:#}");
        ExitCode::FAILURE
    })
}
