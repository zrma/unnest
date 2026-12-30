# 라이선스 적용 범위

- Unnest의 애플리케이션 코드에는 [MIT 라이선스](../LICENSE)가 적용된다.
- 저장소 운영용 생성 도구와 지침의 공통 부분, 수정한 공개 경계 검사기(`scripts/check-publication-boundary.py`)에는 [Apache License 2.0](../LICENSE-APACHE)이 적용된다. 이 파일들은 실행 파일에 포함되지 않는다.
- `scripts/notices.py`가 배포 대상의 Cargo 의존성과 런타임 고지를 모은다. blake2s_simd 1.0.5 패키지에 빠진 MIT 라이선스 원문은 해당 버전의 [배포 소스](https://github.com/oconnor663/blake2_simd/blob/47714dc3c424e82213d7f2eb4a833e3843017be5/LICENSE)에서 가져와 [별도로 보존했다](blake2s_simd-MIT).
