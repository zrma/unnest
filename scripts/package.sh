#!/bin/sh
set -eu
target=x86_64-unknown-linux-musl
out=target/dist
bin=unnest-linux-x86_64
mkdir -p "$out"
export CARGO_PROFILE_RELEASE_STRIP=true
export CFLAGS_x86_64_unknown_linux_musl="-ffile-prefix-map=$HOME=/build -ffile-prefix-map=$PWD=/src"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static -C relocation-model=static -C target-cpu=x86-64 --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src"
cargo build --release --locked --target "$target"
cp "target/$target/release/unnest" "$out/$bin"
file "$out/$bin" | grep 'ELF 64-bit.*x86-64.*statically linked'
if grep -aF -e "$HOME/" -e "$PWD/" "$out/$bin" >/dev/null; then
    echo "빌드 경로 발견" >&2
    exit 1
fi
python3 tests/smoke.py "$out/$bin"
python3 scripts/notices.py > "$out/THIRD-PARTY-NOTICES.txt"
cd "$out"
sha256sum "$bin" > SHA256SUMS
sha256sum -c SHA256SUMS
