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

저장소에서 확인한 GPUI와 gpui_platform 버전은 각각 0.3.0이다. `charlotte_gpui::Root`는 gpui-component 1.1.0의 Root를 다시 내보낸 공개 API다. 기존 앱은 같은 버전의 Root를 한 번만 사용한다. 기본값이 꺼진 Labs를 사용하려면 위의 `charlotte-gpui` 줄을 다음과 같이 바꾼다.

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
- 버튼의 `"increment"`처럼 다시 그릴 때도 유지되는 ID를 쓴다. 입력 필드의 `Entity<InputState>` 또는 `Entity<TextareaState>`와 `FocusHandle`은 뷰를 생성할 때 만들어 보관한다. 링크 열기와 저장, 비동기 처리도 앱이 담당한다.
- 메뉴나 대화상자가 필요하면 창마다 `OverlayHost::new(window, cx)`로 호스트와 스택을 만든다. 창 크기의 상대 위치 컨테이너에 스크롤 영역을 먼저 넣고 호스트를 마지막에 넣는다. 같은 창의 트리거에 스택을 복제해 전달한다.
- 앱의 Escape 처리는 키 이벤트가 버블링할 때 수행하거나 호스트를 앱의 캡처 영역 밖에 둔다. 동기 Button 및 메뉴 콜백에서 연 대화상자는 트리거 위치를 자동으로 받는다. 직접 만든 트리거나 비동기 작업에서는 `.anchor(bounds)`로 창 좌표를 전달한다. 위치를 생략하면 세로로 이동한다. 닫는 즉시 포커스가 돌아간다. 퇴장 화면에는 조작할 수 없는 표면과 필드 미리보기만 남는다.
- 작은 크기는 `.size(ButtonSize::Sm)` 또는 `.size(ControlSize::Sm)`이다. Button과 DropdownMenu는 전자, Select와 Switch, Checkbox는 후자를 쓴다. 테마는 `Theme::light().customize(|t| …)`로 수정할 수 있다. 공개 모션 API는 `motion::{DEFAULT_EASE, ease, cubic_bezier}`다.
- `set_labels(cx, translate)`로 앱 전체의 기본 문구와 접근성 이름을 번역한다. 함수가 `LabelKey`에 대해 `None`을 반환하면 영어를 사용한다. 컴포넌트에 직접 지정한 문구가 우선한다. [한국어 번역 예제](https://github.com/panitdev/charlotte-gpui/blob/main/examples/gallery/korean.rs)는 갤러리에서 `CHARLOTTE_KO=1`로 활성화한다.

### 입력과 전송

```no_run
use charlotte_gpui::{InputState, TextareaState};
use gpui::{App, AppContext, Window};

fn fields(window: &mut Window, cx: &mut App) {
    let password = cx.new(|cx| InputState::builder().masked(true).build(window, cx));
    let draft = cx.new(|cx| TextareaState::builder()
        .max_rows(8).submit_on_enter(true).build(window, cx));
    // 앱에서는 두 Entity를 뷰에 보관한다.
}
```

`Input::new(id, &password)`와 `Textarea::new(id, &draft)`에 각 상태를 전달한다. `TextEvent::Change`는 확정된 편집값을 전달한다. 단일 행과 제출을 켠 여러 줄 편집기에서 Enter는 `Submit`을 발생시킨다. 여러 줄에서 Shift+Enter는 줄을 바꾼다. 조합 중에는 전송하지 않으며 IME가 확정 후 같은 Enter를 전달하면 한 번 제출한다.

암호 필드는 표시와 접근성 값을 가린다. 모든 `TextEvent`의 Debug 출력은 문자열을 숨긴다. 앱이 이벤트와 `value(cx)`로 받은 원문을 기록하지 않도록 주의한다. 비활성화는 네이티브 실행 취소 기록을 지운다. [편집 및 조합 지침](https://github.com/panitdev/charlotte-gpui/blob/main/docs/ime.md)에 동기화와 검증 범위를 정리했다.

### Labs의 상태와 식별자

- `AgentStep::new(id, title, body)`의 ID는 같은 부모 안에서 고유해야 한다. `AgentRun`에 `.thinking(step)`이나 `.tool(status, step)`으로 넣어도 단계의 ID를 사용한다. `SidebarSection::new(id, items)`는 표시 이름을 바꿔도 상태를 유지한다. 접기 상태의 키는 패널 경로와 섹션 ID의 쌍이다.
- `AgentChat`에서 `.reply(...)`와 사용자 정의 답변인 `.turn(...)`만 읽지 않은 답변에 포함한다. 발신자 머리말과 안내는 `.metadata(id, body)`로 넣는다. `.history_len(n)`은 맨 앞의 n개 행을 불러온 기록으로 처리한다. 사용자 메시지와 메타데이터도 행 수에 포함한다.
- 대화별로 `ChatScrollHandle::default()`를 보관해 `.scroll_handle(&handle)`로 연결한다. `handle.position()`으로 맨 위의 턴 ID와 가려진 비율을 저장한다. 복귀 전에 `handle.restore(position)`을 호출하면 해당 턴이 처음 그려지는 프레임부터 저장한 위치가 보인다. 이미 마운트된 경우 앱이 다시 그리기를 요청한다. 턴이 삭제됐다면 `handle.cancel_restore()`로 대기를 취소한다.
- `.composer(&draft, send)`는 Enter를 직접 처리한다. 같은 초안에서 별도 `Submit` 구독으로 전송을 중복 처리하지 않는다. 스트리밍 속도는 `StreamOptions::default().min_rate(40)`처럼 초당 유니코드 스칼라 수로, 시간은 밀리초로 지정한다.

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

Linux X11 가상 창에서 주요 동작과 Fcitx5 한글 전송을 확인했다. Wayland 실기기, 다른 입력기, 보조 기술의 실제 읽기 순서와 하드웨어에서의 렌즈 프레임 비용은 별도 검증 대상이다. 키보드 포커스, GPUI 역할과 접근성 이름을 사용하며 브라우저 DOM 속성이나 HTML 폼 제출은 제공하지 않는다. 아이콘 전용 버튼에는 `.aria_label(...)`로 접근성 이름을 지정한다. Liquid Glass는 직접 그리는 표면 색을 이용하며 임의의 창 배경을 샘플링하지 않는다.

## 버전 정책

[ZeroVer](https://0ver.org/)를 따른다. 버전은 `0.x.y`를 유지하며 `1.0`은 계획하지 않는다.

- 호환성이 깨지는 변경은 `x`를 올린다. 최소 지원 GPUI의 `0.x`가 바뀌는 경우도 포함한다. GPUI 타입이 공개 API에 드러나기 때문이다.
- 호환되는 기능 추가와 수정은 `y`를 올린다. `labs` 기능에도 같은 규칙을 적용한다.

Cargo는 `"0.1.0"`을 `0.1.x`로 해석하므로 `cargo update`로 호환되지 않는 버전이 설치되지 않는다. 변경 내용은 [변경 기록](https://github.com/panitdev/charlotte-gpui/blob/main/CHANGELOG.md)에서 확인한다.

## 라이선스와 자산

Charlotte GPUI 포트는 MIT 또는 Apache-2.0 중 하나를 선택해 사용할 수 있다(`MIT OR Apache-2.0`). 원본 React 컴포넌트인 [Charlotte](https://github.com/panitdev/charlotte)는 MIT로 제공한다.

GPUI, gpui_platform, gpui-component의 패키지 메타데이터는 Apache-2.0이다. 시스템 글꼴과 문자 기호를 사용하며 폰트 파일이나 외부 아이콘 묶음을 배포하지 않는다. 앱이 추가하는 글꼴과 아이콘의 재배포 조건은 해당 자산의 라이선스를 따른다.
