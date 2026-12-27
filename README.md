# Charlotte GPUI

Rust 2024 기반 GPUI 데스크톱 앱에서 Charlotte의 기본 컴포넌트 11종과 Liquid Glass 효과를 사용할 수 있다. 실험 컴포넌트 9종은 같은 크레이트의 `labs` 기능으로 제공한다.

## 설치

Linux 앱에서 crates.io 버전을 사용하려면 `Cargo.toml`에 다음 의존성을 추가한다. 소스에서 직접 빌드하는 방법은 [로컬 개발](#로컬-개발)을 참고한다.

```toml
[dependencies]
charlotte-gpui = "0.1.0"
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["wayland", "x11"] }
```

저장소에서 확인한 GPUI와 gpui_platform 버전은 각각 0.3.0이다. 편집기용 gpui-component 1.1.0은 라이브러리 내부에서 관리한다. 기본값이 꺼진 Labs를 사용하려면 위의 `charlotte-gpui` 줄을 다음과 같이 바꾼다.

```toml
charlotte-gpui = { version = "0.1.0", features = ["labs"] }
```

## 첫 번째 버튼

아래 코드를 앱의 `src/main.rs`에 넣고 `cargo run`을 실행한다. 버튼을 누르면 뷰에 저장한 횟수가 증가하고 `cx.notify()`가 새 문구로 다시 그리기를 요청한다.

```no_run
use charlotte_gpui::{Button, Root, init};
use gpui::{App, Context, Window, WindowOptions, div, prelude::*};

struct Counter {
    count: u64,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = Button::new("increment")
            .label(format!("누른 횟수 {}", self.count))
            .on_click(cx.listener(|this, _, _, cx| {
                this.count += 1;
                cx.notify();
            }));
        div().p_6().child(button)
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        init(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.open_window(WindowOptions::default(), |window, cx| {
            let view = cx.new(|_| Counter { count: 0 });
            cx.new(|cx| Root::new(view, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

## 앱에 연결하기

| 가져올 경로 | 컴포넌트 |
| --- | --- |
| `charlotte_gpui` | Card, Label, Button, Checkbox, Switch, Input, Textarea, DropdownMenu, Select, Dialog 및 AlertDialog, Table |
| `charlotte_gpui::labs` | ActionRow, Collapsible, Sidebar, CommandDrawer, FlowDialog, StreamText, AgentRun, AgentChat, AmbientBackground |

- 앱 시작 시 `init(cx)`를 한 번 호출하고 창마다 최상위 뷰를 `Root`로 감싸 키보드 탐색과 편집기를 연결한다. gpui-component를 이미 초기화한 앱에서는 `init`을 생략하고 `Theme::light().apply(cx)` 또는 `Theme::dark().apply(cx)`를 호출한다. 테마를 바꾸면 같은 팔레트를 각 빌더의 `.theme(t)`에도 전달한다.
- 버튼의 `"increment"`처럼 다시 그릴 때도 유지되는 ID를 쓴다. 입력 필드의 `Entity<TextState>`와 `FocusHandle`은 뷰를 생성할 때 만들어 보관한다. 링크 열기와 저장, 비동기 처리도 앱이 담당한다.
- 메뉴나 대화상자가 필요하면 창마다 `OverlayHost::new(window, cx)`로 호스트와 스택을 만든다. 창 크기의 상대 위치 컨테이너에 스크롤 영역을 먼저 넣고 호스트를 마지막에 넣는다. 같은 창의 트리거에 스택을 복제해 전달한다.

## 로컬 개발

앱과 [charlotte-gpui 저장소](https://github.com/panitdev/charlotte-gpui)가 같은 상위 디렉터리에 있으면 설치 예제의 `charlotte-gpui` 줄을 다음과 같이 바꾼다.

```toml
charlotte-gpui = { path = "../charlotte-gpui" }
```

저장소 루트에서 [갤러리](https://github.com/panitdev/charlotte-gpui/blob/main/examples/gallery.rs)를 실행할 수 있다.

```sh
cargo run --locked --example gallery
cargo run --locked --example gallery --features labs
```

기본 갤러리에는 [설정 폼](https://github.com/panitdev/charlotte-gpui/blob/main/examples/gallery/settings.rs), 기본 컴포넌트, [표와 중첩 모달](https://github.com/panitdev/charlotte-gpui/blob/main/examples/gallery/overlays.rs)이 있다. 두 번째 명령은 Labs 탭에 Navigation, Flows, Streaming, Ambient를 추가한다. Streaming 예제는 로컬에서 응답을 생성한다.

`bash scripts/check-package.sh`는 배포 파일 목록을 검사하고 묶음에서 추출한 갤러리를 독립 앱으로 빌드한다. 기본 빌드에서 Labs가 제외되는지와 Labs 활성화 빌드를 모두 확인한다.

## 플랫폼과 접근성

Linux X11 가상 창에서 주요 동작을 확인했다. Wayland 실기기, 한글 IME 조합, 보조 기술의 실제 읽기 순서와 렌즈의 프레임 비용은 별도 검증 대상이다. 키보드 포커스, GPUI 역할과 접근성 이름을 사용하며 브라우저 DOM 속성이나 HTML 폼 제출은 제공하지 않는다. 아이콘 전용 버튼에는 `.aria_label(...)`로 접근성 이름을 지정한다. Liquid Glass는 직접 그리는 표면 색을 이용하며 임의의 창 배경을 샘플링하지 않는다.

## 버전 정책

[ZeroVer](https://0ver.org/)를 따른다. 버전은 `0.x.y`를 유지하며 `1.0`은 계획하지 않는다.

- 호환성이 깨지는 변경은 `x`를 올린다. 최소 지원 GPUI의 `0.x`가 바뀌는 경우도 포함한다. GPUI 타입이 공개 API에 드러나기 때문이다.
- 호환되는 기능 추가와 수정은 `y`를 올린다. `labs` 기능에도 같은 규칙을 적용한다.

Cargo는 `"0.1.0"`을 `0.1.x`로 해석하므로 `cargo update`로 호환되지 않는 버전이 설치되지 않는다. 변경 내용은 [변경 기록](https://github.com/panitdev/charlotte-gpui/blob/main/CHANGELOG.md)에서 확인한다.

## 라이선스와 자산

Charlotte GPUI 포트는 MIT 또는 Apache-2.0 중 하나를 선택해 사용할 수 있다(`MIT OR Apache-2.0`). 이 조건은 이 저장소의 GPUI 포트에만 적용된다.

GPUI, gpui_platform, gpui-component의 패키지 메타데이터는 Apache-2.0이다. 시스템 글꼴과 문자 기호를 사용하며 폰트 파일이나 외부 아이콘 묶음을 배포하지 않는다. 앱이 추가하는 글꼴과 아이콘의 재배포 조건은 해당 자산의 라이선스를 따른다.
