#!/bin/sh
# 공개 후 Linux의 격리된 임시 설치본으로 실제 업데이트 경로를 검사한다.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
cp -R Cargo.toml Cargo.lock src "$tmp/"
cd "$tmp"
# 자체 업데이트 명령이 없는 초기 버전 대신 현재 코드를 낮은 테스트 버전으로 빌드한다.
python3 - "$version" <<'PY'
from pathlib import Path
import sys
for name in ["Cargo.toml", "Cargo.lock"]:
    p = Path(name)
    key = f'name = "unnest"\nversion = "{sys.argv[1]}"'
    assert p.read_text().count(key) == 1
    p.write_text(p.read_text().replace(key, 'name = "unnest"\nversion = "0.0.0"'))
PY
cargo build --locked
cp target/debug/unnest ./unnest
./unnest update --dry-run
cmp target/debug/unnest ./unnest
./unnest update --version "v$version"
test "$(./unnest --version)" = "unnest $version"
sha256sum unnest > installed.sha256
./unnest update
sha256sum -c installed.sha256
cp target/debug/unnest ./unnest
./unnest update
sha256sum -c installed.sha256
