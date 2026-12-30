## Project Overlay

- `src/volumes.rs`는 분할 조각 탐색과 읽기, `src/split_zip.rs`는 분할 ZIP의 위치 변환을 담당한다. 분할 RAR 합성 샘플은 `tests/volumes.py`에 있다.
- `src/archive.rs`는 형식별 목록 조회와 스트림 해제를 담당한다.
- `src/password.rs`는 터미널과 표준 입력에서 암호를 읽는다. 암호를 명령 인자나 로그에 기록하지 않는다. 암호화 검증은 `tests/encrypted.py`의 합성 샘플을 사용한다.
- `src/names.rs`는 문자셋과 경로, `src/plan.rs`는 구조와 충돌, `src/main.rs`는 CLI와 쓰기를 담당한다.
- `scripts/check.sh`로 계약과 Rust 검사를 실행한다. `tests/smoke.py`는 합성 샘플로 각 형식을 검증한다.
- Linux x86_64에서는 `scripts/package.sh`로 정적 실행 파일을 빌드하고 실제 해제 테스트를 실행한다.
- `src/update.rs`는 버전 선택과 실행 파일 검증 및 교체를 담당한다. 최신 버전 공개 뒤 해당 태그에서 CI를 수동 실행하면 임시 설치본으로 실제 업데이트를 확인한다.
- main CI의 검증된 커밋만 태그한다. 배포 파일과 체크섬을 다시 내려받아 검증한다.

## Related Documents

- [사용법과 지원 범위](../README.md)
