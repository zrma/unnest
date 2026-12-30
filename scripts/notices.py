"""배포 대상에 포함되는 Cargo 패키지별 라이선스 원문을 수집한다."""
import json
import subprocess
from pathlib import Path

metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--format-version", "1",
    "--filter-platform", "x86_64-unknown-linux-musl",
]))
for path in ["LICENSE", "licenses/rust-MIT", "licenses/musl-COPYRIGHT"]:
    print(path, Path(path).read_text(), sep="\n")
for package in sorted(metadata["packages"], key=lambda p: p["name"]):
    if package["source"] is None:
        continue
    root = Path(package["manifest_path"]).parent
    files = sorted(p for p in root.iterdir() if p.is_file()
                   and p.name.upper().startswith(("LICENSE", "COPY", "NOTICE")))
    if not files and package["name"] == "blake2s_simd" and package["version"] == "1.0.5":
        files = [Path("licenses/blake2s_simd-MIT")]
    if not files:
        raise SystemExit(f"라이선스 파일 누락 {package['name']}")
    print(package["name"], package["version"], package["license"])
    for path in files:
        print(path.name, path.read_text(), sep="\n")
