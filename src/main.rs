mod archive;
mod names;
mod password;
mod plan;
mod update;
use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use rustix::fs::{CWD, RenameFlags, renameat_with, statvfs};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Seek, Write},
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
    about = "ZIP, 7z, RAR, TAR, TAR.GZ, TGZ, GZ를 원본 옆에 풉니다. 기존 결과는 건드리지 않습니다."
)]
struct Args {
    #[command(subcommand)]
    command: Option<Action>,
    /// 압축 파일 하나 또는 폴더
    #[arg(default_value = ".")]
    path: PathBuf,
    /// 출력 파일을 만들지 않고 이름과 구조 확인
    #[arg(short = 'n', long)]
    dry_run: bool,
    /// UTF-8 표시가 없는 파일명의 문자셋 (auto, utf-8, cp949, cp932, gbk, big5)
    #[arg(short,long,default_value="auto",value_parser=names::parse)]
    encoding: names::Selection,
    /// 터미널에서 한 번 입력한 암호를 이번 실행의 모든 압축 파일에 사용
    #[arg(long, conflicts_with = "password_stdin")]
    same_password: bool,
    /// 암호가 필요할 때 표준 입력 첫 줄을 읽어 이번 실행에 공유
    #[arg(long)]
    password_stdin: bool,
    /// 하위 폴더의 압축 파일도 검색 (심볼릭 링크 제외)
    #[arg(short, long)]
    recursive: bool,
    /// 압축 파일마다 최대 해제 크기 (GiB)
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

fn scan(args: &Args) -> Result<Vec<PathBuf>> {
    let start = &args.path;
    let meta = fs::symlink_metadata(start)?;
    if meta.is_file() && archive::identify(start).is_some() {
        return Ok(vec![start.clone()]);
    }
    ensure!(
        meta.is_dir(),
        "지원하는 압축 파일 또는 디렉터리를 지정하세요"
    );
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
            if ty.is_file() && archive::identify(&child.path()).is_some() {
                archives.push(child.path())
            }
        }
    }
    archives.sort();
    Ok(archives)
}

struct Output {
    file: Option<File>,
    left: u64,
    progress: std::rc::Rc<std::cell::Cell<(u64, Instant)>>,
    total: u64,
}

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.len() as u64 > self.left {
            return Err(io::Error::other("실제 해제 크기 초과"));
        }
        let Some(file) = &mut self.file else {
            self.left -= buf.len() as u64;
            return Ok(buf.len());
        };
        let n = file.write(buf)?;
        self.left -= n as u64;
        let (done, mut last) = self.progress.get();
        let done = done + n as u64;
        if last.elapsed() >= Duration::from_secs(2) {
            eprintln!(
                "  {:3}%  {} / {} MiB",
                done * 100 / self.total.max(1),
                done >> 20,
                self.total >> 20
            );
            last = Instant::now();
        }
        self.progress.set((done, last));
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

fn unpack(
    source: &mut archive::Source,
    members: &[archive::Member],
    plan: &plan::Plan,
    out: &Path,
    single: bool,
    limit: u64,
    password: Option<&str>,
) -> Result<()> {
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
    let progress = std::rc::Rc::new(std::cell::Cell::new((0, Instant::now())));
    let mut targets = vec![None; members.len()];
    for e in &plan.entries {
        let path = temp.path().join(&e.path);
        if e.dir {
            fs::create_dir_all(path)?;
        } else {
            fs::create_dir_all(path.parent().context("경로 오류")?)?;
            targets[e.index] = Some((path, e.size));
        }
    }
    source.extract(members, limit, password, |i| {
        // 제외한 메타데이터도 실제 해제 크기 상한을 적용한다.
        let file = targets[i]
            .as_ref()
            .map(|(path, _)| {
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(path)
            })
            .transpose()?;
        Ok(Box::new(Output {
            file,
            left: members[i].size,
            progress: progress.clone(),
            total: plan.total,
        }))
    })?;
    for (path, size) in targets.iter().flatten() {
        ensure!(
            fs::metadata(path)?.len() == *size,
            "파일 크기 불일치 {path:?}"
        );
    }
    let stage = if single {
        temp.path().join(&plan.entries[0].path)
    } else {
        temp.path().to_owned()
    };
    renameat_with(CWD, &stage, CWD, out, RenameFlags::NOREPLACE)
        .context("결과 확정 실패 (이름 충돌 또는 파일시스템 지원 확인)")?;
    if !single {
        let _ = temp.keep();
    }
    Ok(())
}

fn run_one(path: &Path, args: &Args, input: &mut password::PasswordInput) -> Result<bool> {
    let (format, base) = archive::identify(path).context("지원하지 않는 압축 파일명")?;
    let single = format == archive::Format::Gzip;
    let stem: String = base.nfc().collect();
    ensure!(
        names::parts(&stem)?.len() == 1 && !stem.contains(['/', '\\']),
        "잘못된 압축 파일명"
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
    let mut file = File::open(path)?;
    let limit = args.max_gib * GIB;
    // 암호화된 헤더는 목록 조회부터 암호가 필요하다. 본문만 암호화된 경우
    // 미리보기는 암호 없이 제공하고, 실제 해제 때만 입력받는다.
    let mut password = None;
    let (mut source, members, encrypted) =
        match archive::Source::open(format, file.try_clone()?, &stem, limit, None) {
            Ok((source, members, encrypted))
                if !encrypted || args.dry_run || format != archive::Format::Seven =>
            {
                if encrypted && !args.dry_run {
                    password = Some(input.request(args.password_stdin)?);
                }
                (source, members, encrypted)
            }
            Err(e) if !archive::needs_password(&e) => return Err(e),
            _ => {
                // 7z는 리더를 초기화할 때 본문 암호도 전달해야 한다.
                password = Some(input.request(args.password_stdin)?);
                file.rewind()?;
                let (source, members, _) =
                    archive::Source::open(format, file, &stem, limit, password)
                        .context("암호를 확인하세요. 파일이 손상되었을 수도 있습니다")?;
                (source, members, true)
            }
        };
    let plan = plan::make(&members, &stem, args.encoding, limit)?;
    println!(
        "  → {out:?} | {} | {}개 항목 | {:.2} MiB | 상위 폴더 {}단계 제거 | 메타데이터 {}개 제외",
        names::label(plan.codec),
        plan.entries.len(),
        plan.total as f64 / (1 << 20) as f64,
        plan.removed,
        plan.skipped
    );
    if encrypted && args.dry_run {
        println!("  암호화된 압축 파일 (목록만 확인, 본문 암호 검증 안 함)");
    }
    if args.verbose || args.dry_run {
        let max = if args.verbose { usize::MAX } else { 10 };
        for entry in plan.entries.iter().take(max) {
            println!(
                "    {:?}",
                if single {
                    out.clone()
                } else {
                    out.join(&entry.path)
                }
            )
        }
        if plan.entries.len() > max {
            println!(
                "    … 나머지 {}개 (--verbose로 전체 표시)",
                plan.entries.len() - max
            )
        }
    }
    if !args.dry_run {
        let result = unpack(&mut source, &members, &plan, &out, single, limit, password);
        if encrypted {
            result.context("암호화된 파일 해제 실패. 암호와 파일 상태를 확인하세요")?;
        } else {
            result?;
        }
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
        bail!("지원하는 압축 파일이 없습니다")
    }
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);
    let mut shared = password::PasswordInput::default();
    for (index, path) in archives.iter().enumerate() {
        println!("[{}/{}] {:?}", index + 1, archives.len(), path);
        let mut individual = password::PasswordInput::default();
        let input = if args.same_password || args.password_stdin {
            &mut shared
        } else {
            &mut individual
        };
        match run_one(path, &args, input) {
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
