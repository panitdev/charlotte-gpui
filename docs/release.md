# charlotte-gpui 첫 공개 배포 계획

첫 공개 버전은 현재 매니페스트의 `0.1.0`을 후보로 둔다. crates.io에 라이브러리 하나를 올리고 공개 저장소의 `v0.1.0` 태그로 소스를 연결한다. 첫 배포는 관리자가 직접 실행한다. 기존 CI는 검증만 담당한다.

기본 컴포넌트와 Liquid Glass는 기본 설치에 포함한다. Labs는 같은 버전의 `labs` 기능으로만 제공한다. 갤러리는 사용 예제로 묶는다. 실험 기능을 포함한 API 호환성 변경은 다음 마이너 버전으로 넘기고 0.1.x에서는 호환되는 수정만 배포한다.

## 1. 공개 전 결정

- [ ] 권리자가 GPUI 코드와 이식한 Charlotte 원본의 재배포 조건을 확정한다. 필요한 저작권 고지와 라이선스 본문을 정리한다. 확정 전에는 저장소 공개와 레지스트리 업로드를 보류한다.
- [ ] 관리자가 공개 저장소 URL과 crates.io 게시 계정을 정한다. 현재 Git 원격이 설정되어 있지 않다. 이름 `charlotte-gpui`의 사용 가능 여부와 계정 권한을 확인한다. 이름 충돌 시 패키지명, 검사 스크립트, 소비 예제를 함께 갱신한다.

## 2. 배포 후보 커밋

- [ ] Cargo.toml에 확정한 `license` 또는 `license-file`, `repository`를 반영한다. 라이선스와 고지 파일을 `include`와 scripts/check-package.sh의 허용 목록 양쪽에 추가한다. 아카이브에서 필수 파일이 빠져도 검사가 실패하도록 한다.
- [ ] README 첫 설치 예제를 아래 레지스트리 의존성으로 바꾸고 로컬 개발 방법은 별도로 둔다. Linux에서 확인한 범위와 GPUI 버전을 기재한다. README의 라이선스 미확정 문구를 갱신한다.
- [ ] docs.rs에서 Labs도 찾아볼 수 있도록 [문서 빌드 설정](https://docs.rs/about/metadata)에 `features = ["labs"]`를 지정한다. 기본 설치 설정은 유지한다.
- [ ] 변경 기록에 기본 API, Labs 활성화 방법, 알려진 차이와 검증 환경을 남긴다. 후보 커밋의 SHA를 기록한다.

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
