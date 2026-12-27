# Charlotte GPUI

Rust 2024 라이브러리 한 개로 Charlotte UI를 GPUI 앱에 제공한다. 기본 컴포넌트와 실험 컴포넌트는 같은 버전을 사용한다.

## 실행

```sh
cargo run --locked --example gallery
cargo run --locked --example gallery --features labs
```

기본 갤러리는 Settings, Components, Overlays를 제공한다. 두 번째 명령은 Labs 탭에 Navigation, Flows, Streaming, Ambient를 추가한다. Streaming 예제는 로컬에서 응답을 생성한다.

## 앱에 연결하기

Linux에서 같은 상위 디렉터리에 두 저장소가 있다면 앱의 Cargo.toml에 아래 항목을 추가한다.

```toml
[dependencies]
charlotte-gpui = { path = "../charlotte-gpui" }
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["wayland", "x11"] }
```

실험 UI가 필요하면 기존 `charlotte-gpui` 의존성에 `features = ["labs"]`를 추가한다. 앱에서 직접 쓰는 GPUI와 창 백엔드는 별도로 선언한다. 편집기 의존성인 gpui-component 1.1.0은 라이브러리 내부에서 관리한다.

1. 앱 시작 시 `charlotte_gpui::init(cx)`를 한 번 호출한다. gpui-component를 이미 초기화했다면 `Theme::light().apply(cx)` 또는 `Theme::dark().apply(cx)`만 호출한다.
2. 창을 열 때 `OverlayHost::new(window, cx)`로 호스트와 스택을 생성한다. 호스트는 창 크기의 상대 위치 컨테이너에서 스크롤 영역 다음에 배치한다. 같은 창의 트리거에 스택을 복제해 전달한다.
3. 최상위 뷰를 `charlotte_gpui::Root::new(view, window, cx)`로 감싼다. 편집기 Entity와 FocusHandle은 뷰 생성 시 보관하고 상호작용 요소에는 안정적인 ID를 준다.
4. 테마를 변경하면 팔레트를 적용하고 각 빌더의 `.theme(t)`에도 전달한다.

[실행 가능한 앱](examples/gallery.rs), [설정 폼](examples/gallery/settings.rs), [표와 중첩 모달](examples/gallery/overlays.rs)에서 전체 초기화와 이벤트 처리를 볼 수 있다.

| 모듈 | 제공 항목 |
| --- | --- |
| 기본 | Card, Label, Button, Checkbox, Switch, Input, Textarea, DropdownMenu, Select, Dialog 및 AlertDialog, Table |
| `charlotte_gpui::labs` | ActionRow, Collapsible, Sidebar, CommandDrawer, FlowDialog, StreamText, AgentRun, AgentChat, AmbientBackground |

## 플랫폼과 접근성

Linux X11 가상 창에서 주요 동작을 확인했다. Wayland 실기기, 한글 IME 조합과 보조 기술의 실제 읽기 순서는 별도 검증 대상이다. 키보드 포커스, GPUI 역할과 접근성 이름을 사용하며 브라우저 DOM 속성이나 HTML 폼 제출은 제공하지 않는다. 링크 열기와 저장은 앱 콜백에서 처리한다. 앱은 아이콘 전용 버튼에 접근성 이름을 지정해야 한다. Liquid Glass는 직접 그리는 표면 색을 이용하며 임의의 창 배경을 샘플링하지 않는다.

## 배포와 자산

현재 버전은 0.1.0이다. 저장소의 잠금 파일 기준 GPUI와 gpui_platform은 0.3.0, gpui-component는 1.1.0이며 이 세 의존성의 패키지 메타데이터는 Apache-2.0이다. 시스템 글꼴과 문자 기호를 사용하며 폰트 파일이나 외부 아이콘 묶음을 배포하지 않는다. 앱이 추가하는 글꼴과 아이콘의 재배포 조건은 해당 자산의 라이선스를 따른다.

이 저장소와 참조한 Charlotte 소스의 재배포 라이선스는 확정되지 않았다. 공개 배포 전에 권리자가 라이선스를 명시하고 의존성 고지 요건을 검토해야 한다.

저장소에서 `bash scripts/check-package.sh`를 실행하면 배포 파일 목록을 검사하고 묶음에서 추출한 갤러리를 별도 앱으로 빌드한다. 기본 빌드의 Labs 제외 여부와 활성화 빌드를 모두 확인한다.
