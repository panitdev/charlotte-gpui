# charlotte-gpui 첫 공개 배포 계획

첫 공개 버전은 현재 매니페스트의 `0.1.0`을 후보로 둔다. crates.io에 라이브러리 하나를 올리고 공개 저장소의 `v0.1.0` 태그로 소스를 연결한다. 첫 배포는 관리자가 직접 실행한다. 기존 CI는 검증만 담당한다.

기본 컴포넌트와 Liquid Glass는 기본 설치에 포함한다. Labs는 같은 버전의 `labs` 기능으로만 제공한다. 갤러리는 사용 예제로 묶는다. 버전은 [ZeroVer](https://0ver.org/)를 따르며 `1.0`은 계획하지 않는다. 실험 기능과 GPUI `0.x` 변경을 포함해 호환성이 깨지는 변경은 `0.x`의 `x`를 올린다. 0.1.x에서는 호환되는 추가와 수정만 배포한다.

## 1. 공개 전 결정

- [x] Charlotte GPUI 포트는 `MIT OR Apache-2.0`으로 제공한다. 원본 [Charlotte](https://github.com/panitdev/charlotte)는 같은 저작권자가 MIT로 공개했다(`a87b478`).
- [x] 공개 저장소는 [panitdev/charlotte-gpui](https://github.com/panitdev/charlotte-gpui)로 정했다.
- [ ] 게시 직전에 crates.io 이름과 게시 계정의 권한을 확인한다.

## 2. 배포 후보 커밋

- [x] Cargo.toml에 라이선스, 저장소, 두 라이선스 파일을 지정하고 패키지 검사에서 원문과 비교한다.
- [x] README에 레지스트리 설치, 로컬 개발 방법, Linux 검증 범위와 GPUI 버전을 명시한다.
- [x] docs.rs에서 Labs도 찾아볼 수 있도록 [문서 빌드 설정](https://docs.rs/about/metadata)에 `features = ["labs"]`를 지정한다. 기본 설치 설정은 유지한다.
- [x] [변경 기록](../CHANGELOG.md)에 기본 API, Labs 활성화 방법, 알려진 차이와 검증 환경을 남긴다. 후보 커밋은 `v0.1.0` 태그로 기록한다.

```toml
[dependencies]
charlotte-gpui = "0.1.0"
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["wayland", "x11"] }
```

Labs 사용 시 첫 의존성을 `charlotte-gpui = { version = "0.1.0", features = ["labs"] }`로 바꾼다.

## 3. 한 번에 검증

후보 SHA에서 기존 Linux CI를 실행한다. 포맷, Clippy, 테스트, 갤러리 빌드와 패키지 검사를 한 번에 처리한다. 패키지 검사는 묶음을 풀어 독립 앱에서 기본 빌드에 Labs가 빠지는지, Labs를 켜도 빌드되는지 확인한다. 실창·한글 조합·렌즈 비용 검증은 별도로 병렬 진행할 수 있다.

깨끗한 후보 체크아웃에서 다음을 추가 실행한다. 파일 목록에 라이선스와 고지가 있고 내부 작업 자료가 없는지 확인한다. 변경이 생기면 새 SHA로 검증한다.

```sh
cargo package --locked --list
cargo doc --locked --no-deps --all-features
cargo publish --locked --dry-run --registry crates-io
```

## 4. 공개와 확인

1. 관리자가 [Cargo 게시 절차](https://doc.rust-lang.org/cargo/reference/publishing.html)에 따라 인증한다. 게시 직전 후보 SHA, 버전, 깨끗한 작업 트리와 공개 승인을 확인한다.
2. 해당 커밋에서 `cargo publish --locked --registry crates-io`를 한 번 실행한다. 응답이 끊기면 레지스트리에서 버전 등록 여부를 먼저 확인한다.
3. 등록 확인 후 같은 커밋에 주석 태그 `v0.1.0`을 만들고 해당 태그를 공개 저장소에 푸시한다.
4. 새 소비 앱에서 로컬 경로와 기존 잠금 파일 없이 위 설치 예제와 갤러리를 빌드한다. 기본과 Labs를 각각 확인하고 실제로 선택된 버전을 기록한다. crates.io README와 docs.rs의 기본 모듈 및 Labs 문서를 확인한다.
5. 태그, 설치 방법, 검증 결과와 남은 제약을 릴리스 노트에 남긴다. 문서 빌드만 실패하면 로그를 확인하고 별도 수정으로 추적한다.

## 장애 대응

같은 버전을 덮어쓸 수 없다. 일반 오류는 수정 후 `0.1.1`로 배포한다. 심각한 결함으로 신규 설치를 막아야 할 때만 관리자가 [cargo yank](https://doc.rust-lang.org/cargo/commands/cargo-yank.html)를 검토한다. 기존 잠금 파일에는 해당 버전이 남으므로 영향 범위와 교체 버전을 함께 공지한다.
