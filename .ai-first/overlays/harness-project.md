## Project Overlay

- `src/names.rs`는 문자셋과 경로, `src/plan.rs`는 구조와 충돌, `src/main.rs`는 CLI와 쓰기를 담당한다.
- `scripts/check.sh`로 계약과 Rust 검사를 실행한다. `tests/smoke.py`는 Python 표준 라이브러리로 ZIP을 생성한다.
- Linux x86_64에서는 `scripts/package.sh`로 정적 실행 파일을 빌드하고 실제 해제 테스트를 실행한다.
- main CI의 검증된 커밋만 태그한다. 배포 파일과 체크섬을 다시 내려받아 검증한다.

## Related Documents

- [사용법과 지원 범위](../README.md)
