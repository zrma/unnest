# Unnest

ZIP을 파일명과 같은 폴더에 풀고, 중복된 최상위 폴더를 정리하는 CLI다. 한국어, 일본어, 중국어 파일명의 문자셋을 자동으로 추정한다.

## 설치

[Releases](https://github.com/zrma/unnest/releases)에서 Linux x86_64용 실행 파일과 SHA256SUMS를 같은 폴더에 받는다. 아래 명령은 사용자 전용 경로에 설치한다. 기존 설치 파일이 있으면 먼저 버전을 확인한다.

```sh
sha256sum -c SHA256SUMS && mkdir -p "$HOME/bin" &&
  cp -i unnest-linux-x86_64 "$HOME/bin/unnest" &&
  chmod +x "$HOME/bin/unnest"
export PATH="$HOME/bin:$PATH"
unnest --version
```

새 로그인 세션에서도 쓰려면 셸의 시작 설정에 위 PATH 설정을 한 번 추가한다. ZIP이 있는 폴더에서 먼저 미리보기로 결과 경로를 확인한다.

## 자체 업데이트

v0.2.0부터 Linux x86_64에서 현재 실행 파일을 직접 교체할 수 있다. v0.1.0 사용자는 위 설치 방법으로 새 실행 파일을 한 번 설치한다.

```sh
unnest update --dry-run
unnest update
unnest update --version v0.2.0
```

- 기본값은 GitHub Releases의 최신 정식 버전이다. 특정 버전을 지정할 수도 있다. 현재 버전과 같으면 건너뛰고 다운그레이드는 거부한다.
- 미리보기는 버전과 새 버전의 체크섬 목록만 확인한다. 일반 압축 해제는 네트워크를 사용하지 않는다. 이름이 update인 폴더는 `unnest ./update`로 지정한다.
- 본인 소유 실행 파일과 설치 폴더에 대한 쓰기 권한이 필요하다. 심볼릭 링크로 실행하면 실제 실행 파일을 교체한다.
- 동일한 릴리스의 SHA256SUMS와 대조한 뒤 임시 파일의 버전 출력을 검사한다. 검증이 끝나면 같은 파일시스템에서 원자적으로 교체한다. 다운로드나 검증이 실패하면 기존 파일을 유지한다. 배포 파일과 체크섬은 모두 같은 GitHub 저장소에서 받는다.

## 사용법

```sh
unnest . --dry-run -v
unnest .
unnest "자료.zip" --encoding cp949 --dry-run
unnest "자료.zip" --encoding cp949
```

- 기본은 현재 폴더의 ZIP만 순차 처리한다. 하위 폴더까지 검색하려면 `-r`을 붙인다.
- 미리보기는 ZIP당 최대 10개 경로를 보여준다. `-v`로 전부 확인할 수 있다. 미리보기에서는 실제 데이터를 풀거나 CRC를 검사하지 않는다.
- UTF-8 표시를 우선한다. 표시가 없는 이름은 ZIP마다 하나의 문자셋을 추정한다. 한국어 cp949, 일본어 cp932, 중국어 간체 gbk, 번체 big5 또는 utf-8을 직접 지정할 수 있다. 짧거나 모호한 이름은 추정에 실패하거나 잘못 해석될 수 있다. 실패하면 해당 ZIP만 따로 지정해 미리 확인한다. 파일 내용은 변환하지 않는다.
- A.zip에 x.txt만 있으면 A/x.txt로 푼다. 공통 최상위 폴더는 이름이 달라도 한 번 벗긴다. A/A/x.txt도 A/x.txt가 된다. 서로 다른 최상위 폴더가 여럿이면 모두 보존한다.
- 원본은 유지한다. 결과 경로가 있으면 병합하거나 덮어쓰지 않는다. __MACOSX, .DS_Store, Thumbs.db, 이름이 `._`로 시작하는 항목은 제외한다. 링크, 상위 경로 이동, 경로 충돌 등은 거부한다.
- ZIP 하나당 10만 항목, 기본 64 GiB까지 허용한다. 크기 제한은 `--max-gib 128`처럼 변경한다. 해제 전 예상 크기 외에 256 MiB의 여유 공간을 확인한다.
- 같은 위치의 임시 폴더에 기록한 뒤 검증을 마치면 최종 이름으로 변경한다. 강제 종료하면 `.unnest-tmp-*`가 남을 수 있다. 파일시스템이 덮어쓰기 없는 이름 변경을 지원해야 한다.
- Stored, Deflate, Deflate64 ZIP을 지원한다. 암호화, 분할 압축, RAR, 7z는 지원하지 않는다. 원본 권한과 수정 시간은 복원하지 않는다.
- 개별 ZIP 처리에 실패해도 다음 ZIP은 계속 진행한다. 종료 코드 0은 성공 또는 건너뜀, 1은 처리 오류, 2는 인자 오류다.

## 개발

Linux에서 musl 대상으로 빌드하려면 musl-tools와 C 컴파일러가 필요하다. 테스트용 ZIP 생성에는 Python 3 표준 라이브러리를 사용한다. 배포한 실행 파일에는 Python이 필요 없다.

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
rustup target add x86_64-unknown-linux-musl
cargo build --locked --release --target x86_64-unknown-linux-musl
```

## 라이선스

Unnest는 [MIT](LICENSE)로 제공한다. AI-first 생성 도구와 운영 지침, jjcat의 공개 경계 검사기를 수정한 스크립트에는 [Apache-2.0](LICENSE-APACHE)이 적용된다. 바이너리의 외부 구성 요소에 대한 고지는 릴리스에 함께 제공한다.
