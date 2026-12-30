# Unnest

Unnest는 압축 파일을 하나씩 풀고 중복된 최상위 폴더를 정리하는 명령줄 도구다. 한국어, 일본어, 중국어 파일명의 문자셋을 추정하며 별도의 압축 프로그램 없이 실행된다.

## 지원 형식

| 형식 | 입력 예시 | 결과 |
|---|---|---|
| ZIP | `photos.zip` | `photos/` |
| 7z | `photos.7z` | `photos/` |
| RAR | `photos.rar` | `photos/` |
| TAR | `photos.tar` | `photos/` |
| TAR.GZ, TGZ | `photos.tar.gz`, `photos.tgz` | `photos/` |
| GZ | `report.txt.gz` | `report.txt` 파일 |

확장자의 대소문자는 구분하지 않는다. 단일 GZ는 원본 이름에서 마지막 `.gz`만 제거한다. GZ 헤더에 기록된 이름은 사용하지 않는다. 같은 결과 경로가 이미 있으면 건너뛴다.

## 설치

[Releases](https://github.com/zrma/unnest/releases)에서 Linux x86_64용 실행 파일과 SHA256SUMS를 같은 폴더에 받는다. 아래 명령은 사용자 전용 경로에 설치한다. 기존 설치 파일이 있으면 먼저 버전을 확인한다.

```sh
sha256sum -c SHA256SUMS && mkdir -p "$HOME/bin" &&
  cp -i unnest-linux-x86_64 "$HOME/bin/unnest" &&
  chmod +x "$HOME/bin/unnest"
export PATH="$HOME/bin:$PATH"
unnest --version
```

새 로그인 세션에서도 쓰려면 셸의 시작 설정에 위 PATH 설정을 한 번 추가한다. 압축 파일이 있는 폴더에서 먼저 미리보기로 결과 경로를 확인한다.

## 자체 업데이트

v0.2.0부터 Linux x86_64에서 현재 실행 파일을 직접 교체할 수 있다. v0.1.0 사용자는 위 설치 방법으로 새 실행 파일을 한 번 설치한다.

```sh
unnest update --dry-run
unnest update
unnest update --version v0.4.0
```

- 기본값은 GitHub Releases의 최신 정식 버전이다. 특정 버전을 지정할 수도 있다. 현재 버전과 같으면 건너뛰고 다운그레이드는 거부한다.
- 미리보기는 버전과 새 버전의 체크섬 목록만 확인한다. 일반 압축 해제는 네트워크를 사용하지 않는다. 이름이 update인 폴더는 `unnest ./update`로 지정한다.
- 본인 소유 실행 파일과 설치 폴더에 대한 쓰기 권한이 필요하다. 심볼릭 링크로 실행하면 실제 실행 파일을 교체한다.
- 동일한 릴리스의 SHA256SUMS와 대조한 뒤 임시 파일의 버전 출력을 검사한다. 검증이 끝나면 같은 파일시스템에서 원자적으로 교체한다. 다운로드나 검증이 실패하면 기존 파일을 유지한다. 배포 파일과 체크섬은 모두 같은 GitHub 저장소에서 받는다.

## 사용법

```sh
unnest . --dry-run -v
unnest .
unnest "사진.7z" -n
unnest "문서.rar"
unnest "backup.tar.gz"
unnest "자료.zip" --encoding cp949 --dry-run
unnest "자료.zip" --encoding cp949
```

- 기본은 현재 폴더의 지원 형식만 순차 처리한다. 하위 폴더까지 검색하려면 `-r`을 붙인다.
- 미리보기는 압축 파일당 최대 10개 경로를 보여준다. `-v`로 전부 확인할 수 있다. 미리보기는 결과를 기록하지 않는다. TAR 계열과 GZ는 크기와 구조를 확인하기 위해 스트림을 끝까지 읽으므로 큰 파일은 시간이 걸린다. 실제 해제할 때도 먼저 이 과정을 거친다.
- 유니코드로 기록된 이름을 우선한다. ZIP, 구형 RAR, TAR 등에서 인코딩 표시가 없는 이름은 압축 파일마다 하나의 문자셋을 추정한다. 한국어 cp949, 일본어 cp932, 중국어 간체 gbk, 번체 big5 또는 utf-8을 직접 지정할 수 있다. 짧거나 모호한 이름은 추정에 실패하거나 잘못 해석될 수 있다. 실패하면 해당 파일만 따로 지정해 미리 확인한다. 파일 내용은 변환하지 않는다.
- A.zip에 x.txt만 있으면 A/x.txt로 푼다. 공통 최상위 폴더는 이름이 달라도 한 번 벗긴다. A/A/x.txt도 A/x.txt가 된다. 서로 다른 최상위 폴더가 여럿이면 모두 보존한다.
- 원본은 유지한다. 결과 경로가 있으면 병합하거나 덮어쓰지 않는다. __MACOSX, .DS_Store, Thumbs.db, 이름이 `._`로 시작하는 항목은 제외한다. 링크, 상위 경로 이동, 경로 충돌 등은 거부한다.
- 압축 파일 하나당 10만 항목, 기본 64 GiB까지 허용한다. 크기 제한은 `--max-gib 128`처럼 변경한다. 해제 전 예상 크기 외에 256 MiB의 여유 공간을 확인한다.
- 같은 위치의 임시 폴더에 기록한 뒤 검증을 마치면 최종 이름으로 변경한다. 강제 종료하면 `.unnest-tmp-*`가 남을 수 있다. 파일시스템이 덮어쓰기 없는 이름 변경을 지원해야 한다.
- ZIP은 Stored, Deflate, Deflate64를 지원한다. 7z와 RAR은 Solid 압축도 처리하되 사전 크기 등 디코더 자원 제한을 넘으면 중단한다. 분할 압축과 특수 파일은 지원하지 않는다. 원본 권한과 수정 시간은 복원하지 않는다.
- 개별 압축 파일 처리에 실패해도 다음 파일은 계속 진행한다. 종료 코드 0은 성공 또는 건너뜀, 1은 처리 오류, 2는 인자 오류다.

## 암호가 있는 파일

ZIP(ZipCrypto, WinZip AES), 7z(AES), RAR 4·5 계열의 암호화 파일을 지원한다. 7z와 RAR은 파일명이 암호화된 경우에도 암호를 입력해 목록을 볼 수 있다.

```sh
unnest "사진.7z"          # 암호가 필요하면 터미널에서 입력
unnest . --same-password # 같은 암호를 쓰는 여러 파일에 한 번만 입력
unnest -rn               # 하위 폴더까지 결과 경로 미리보기
```

- 기본값은 압축 파일마다 별도 입력이다. 입력한 암호는 화면에 표시하지 않는다. 일반 파일과 기존 결과가 있는 파일에는 암호를 묻지 않는다.
- `--same-password`는 현재 실행에서만 암호를 공유한다. 암호가 다른 파일이 있으면 해당 파일을 따로 다시 실행한다.
- 자동화에서는 `--password-stdin`으로 표준 입력의 첫 줄을 읽어 한 번의 실행에 공유할 수 있다. 비밀 관리 도구의 출력을 파이프로 연결한다. 터미널에서 직접 입력할 때는 이 옵션을 생략한다. 명령 인자로 암호를 전달하는 옵션은 없다.
- 암호는 비어 있지 않은 UTF-8 문자열로 최대 4096바이트까지 받는다. 압축 파일 하나에는 같은 암호를 사용해야 한다. `--encoding`은 파일명에만 적용한다.
- `--dry-run`은 파일 목록이 암호화된 경우에만 암호를 요청한다. 목록 조회 성공만으로 본문 암호가 맞는지는 확인할 수 없다.
- 암호가 틀리거나 입력을 취소하면 해당 파일의 처리가 실패하고 다음 파일로 넘어간다. 실패한 결과는 최종 경로에 남기지 않는다.

## 개발

Linux에서 musl 대상으로 빌드하려면 musl-tools와 C 컴파일러가 필요하다. CLI 테스트는 Python 3 표준 라이브러리와 합성 압축 샘플을 사용한다. 배포한 실행 파일에는 Python이 필요 없다.

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
rustup target add x86_64-unknown-linux-musl
cargo build --locked --release --target x86_64-unknown-linux-musl
```

## 라이선스

Unnest는 [MIT 라이선스](LICENSE)로 배포한다. 개발용 파일의 라이선스 범위는 [별도 고지](licenses/README.md)에 정리했다. 실행 파일에 포함된 외부 구성 요소의 고지는 각 릴리스의 `THIRD-PARTY-NOTICES.txt`에서 확인할 수 있다.
