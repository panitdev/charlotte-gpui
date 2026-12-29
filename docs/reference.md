# React 비교 기준

원본은 `../charlotte`의 `d6ab9370316f42ff865992efc5c235ecc53370a6`이다. 동작과 기본값은 `packages/*/src`, 색상은 `packages/theme/theme.css`를 따른다. 이 기록은 소스와 초기 렌더링 결과를 기준으로 한다. 아래에는 초기 기준과 이후의 GPUI 검증 결과를 구분해 기록했다. 브라우저와 동일한 장비에서의 접근성·프레임 비용 비교는 남아 있다.

## 라이트·다크 샘플

[render.jsx](reference/render.jsx)는 원본 스토리와 데모를 React로 정적 렌더링하고 Storybook CSS를 포함한 HTML 두 개를 만든다. 저장소 루트에서 아래 명령을 실행한다. 원본에 해당 리비전의 의존성과 Storybook 빌드가 이미 있으면 마지막 줄만 원본 디렉터리에서 실행하면 된다. Rust 빌드에는 Bun이나 원본이 필요 없다.

```sh
cd ../charlotte
bun install --frozen-lockfile
bun run storybook:build
bun - < ../charlotte-gpui/docs/reference/render.jsx
```

- `/tmp/charlotte-light.html`은 기본 토큰, `/tmp/charlotte-dark.html`은 루트의 `.dark` 토큰을 사용한다. 왼쪽은 Switch와 Button, 오른쪽은 Card, Input, Textarea, Checkbox다. Label은 연결된 컨트롤과 함께 나온다. 열 배치는 비교용이며 이벤트는 연결하지 않는다.
- 두 화면 모두 콘텐츠 영역 **960 × 720 논리 px**, 배율 **1×**, 브라우저 확대 **100%**, 루트 **16px**로 맞춘다. Dialog는 너비 639px와 640px도 비교한다. 확대된 Switch는 `LiquidGlass` 스토리 자체의 2.5배 변환이다. 치수는 `Sizes`에서 잰다.
- Storybook은 Geist 변수를 지정하지 않아 `ui-sans-serif, system-ui, sans-serif` 순서로 대체한다. 이 Linux 환경의 `fc-match system-ui`는 Noto Sans, `fc-match sans:lang=ko`는 Noto Sans CJK KR, `fc-match monospace`는 Noto Sans Mono다. GPUI는 `.SystemUIFont`로 시작한다. 실제 선택된 글꼴과 글자 폭 차이는 여백과 따로 기록한다.
- 조작 비교에는 원본에서 `bun run dev`로 Storybook을 열고 [Switch / Liquid Glass](http://localhost:6006/iframe.html?id=components-switch--liquid-glass&viewMode=story)처럼 각 스토리를 단독으로 사용한다. 다크 모드는 미리보기 문서의 `html`에 `dark` 클래스를 준다.

| 초기 상태 | 라이트 | 다크 |
| --- | --- | --- |
| 배경 / 본문 | `1` / `0.145` | `0.145` / `0.985` |
| Card 표면 / 테두리 | `1` / `0.922` | `0.205` / `1 @ 10%` |
| 기본 Button 배경 / 글자 | `0.205` / `0.985` | `0.922` / `0.205` |
| Switch 켬 트랙 / 손잡이 | `0.205` / `1` | `0.922` / `0.205` |
| Switch 끔 트랙 / 손잡이 | `0.922` / `1` | `1 @ 12%` / `0.985` |

표의 수치는 무채색 `oklch(L 0 0 / alpha)`의 L과 합성 전 알파다. 다크 끔 트랙은 `--input`의 15%에 `fill-input/80`을 적용한다.

## 스토리 대응표

단계는 [포팅 계획](../PORTING_PLAN.md)의 갤러리 구현 목표다. 이름은 `stories/components`와 `stories/labs`의 export 이름이며 `.tsx`만 적은 항목은 `apps/docs/components/demos`에서 가져온다. 이 표는 원본 기준이다. GPUI의 독립 Label은 연결한 컨트롤에 포커스만 전달한다. 클릭으로 전환하려면 Switch의 내장 `label`을 사용한다.

| 단계 | 대상 | 스토리 또는 데모 | 비교할 상태와 차이 |
| --- | --- | --- | --- |
| 1 | Card | card.tsx | Production, 우측 Logs, 하단 Roll back / Redeploy. 반경 14px, 패딩과 섹션 간격 24px |
| 1 | Label | label.tsx | Marketing emails 클릭으로 처음 꺼진 Switch 토글. Switch의 WithLabel은 처음 켜짐 |
| 1 | Button | Variants, Loading, AnimateWidth, AllSizes | 6종, 높이 32/36/40/44px, Synchronize 2초 로딩. 아이콘 전 크기, fullWidth, loadingText는 소스로 보완 |
| 2 | Switch | Default, Sizes, LiquidGlass, Uncontrolled, Controlled, Disabled, WithLabel, WithIcons, ToggleList, RightToLeft, InForm | 외부 갱신, RTL, 40행의 0.5px 구분선, notifications 제출값 |
| 2 | Checkbox | Default, Sizes, LiquidGlass, Indeterminate, Disabled, Invalid, InForm | 16/20px, Email만 선택 시 부모는 가로줄, newsletter 제출값 |
| 2 | Input | AllTypes, EmailField | ops@example.com에서 도메인 삭제 후 포커스를 잃으면 오류, 재포커스 즉시 숨김. AllTypes는 빈 div를 반환하는 decorator가 있어 소스 확인 필요 |
| 2 | Textarea | textarea.tsx | Release notes, What changed?, 최소 높이 64px, 여러 줄 편집 |
| 3 | DropdownMenu | Default, ClickToReplaceSubmenus, NestedSelectGoesBack, CloseOnSelect, CustomBackRow, BackRowOnBottom, BackRowAuto, CustomTrigger, Selections, TriggerExpandsToMenu, TriggerExpandsToSelectedValue, TriggerWiderThanMenu, TriggerExpandsLeftAligned | 하위 메뉴에서 선택 후 뒤로 가기와 전체 닫기 구별, 트리거 너비와 정렬 |
| 3 | Select | Default, Sizes, AlongsideInput, Grouped, Controlled, Disabled, Invalid, LongList, InForm | 키보드 탐색, 긴 목록 스크롤, 선택값과 포커스 복귀 |
| 3 | Dialog | DestructiveConfirmation, FormDialog, BothVariants | 창 크기 변경 전후 입력 유지, 외부 클릭과 Escape |
| 3 | ↳ AlertDialog | Default, Destructive, AsyncAction | 초기 포커스, 외부 클릭 차단, 비동기 처리 |
| 3 | Table | Credentials, ShadcnCompatible, SortAndSelect, Density, Plain, StickyHeader, EmptyAndLoading | 정렬과 선택, 헤더 고정, 빈 상태와 로딩 |
| 4 | ActionRow | Default, LabelOnly, Destructive, AccentIcons, Disabled, Interactive | 아이콘, 비활성, 행 클릭 |
| 4 | Collapsible | Default, Disabled, Controlled | 외부 열림 상태 |
| 4 | Sidebar | Default, Submenu, Links, Collapsible | 하위 탐색과 접기 |
| 4 | CommandDrawer | Default, Nested | 중첩과 복귀 |
| 4 | FlowDialog | Default, SingleView, NonDismissible, Mobile | 닫기 제한과 좁은 창 |
| 4 | StreamText | stream-text.tsx | 160ms 간격의 불균등한 문자열 추가와 Replay |
| 4 | AgentRun | States, WithMessages, Thinking, ExpansibleTools, Restored, ThinkingControlled, ThinkingStreamed, LLMStreaming, Streaming, BurstStreaming, PendingThenResolved, StreamReveal, Tail | 복원, 도구 펼치기, 스트리밍 중 재배치 |
| 4 | AgentChat | History, JumpToLatest, Streaming, Queued, ApprovalWaiting, ApprovalSaving, Notices, ShortQuote, LongQuote, ThreadLinks, Retry, Empty, CustomLabels, Markdown | 스크롤 위치, 대기와 재시도 |
| 4 | AmbientBackground | Default, Contained | 표시 범위, 모션 줄이기, 프레임 비용 |

## Liquid Glass 판정 기준

- Switch의 기본 트랙은 46 × 20px, 손잡이는 25 × 16px이며 시작점과 끝점은 x=2와 19다. 작은 트랙은 36 × 16px, 손잡이는 20 × 13px이며 x=1.5와 14.5다. RTL에서는 진행 방향을 뒤집는다.
- 수평 이동 3px 미만은 탭이다. 한 번이라도 3px에 도달하면 드래그로 처리하며 놓을 때 손잡이 시작 좌표가 중점(10.5 또는 8)을 **넘어야** 켜진다. 후속 클릭은 무시하고 취소하면 원래 값으로 돌아간다. 원본은 끝을 넘는 이동량의 25%를 반영한다. GPUI는 긴 드래그에서도 손잡이가 지나치게 멀어지지 않도록 `4 × tanh(초과 픽셀 / 16)`으로 제한한다. 32px를 넘겨 움직이면 원본은 8px, 포트는 약 3.86px 이동한다.
- 원본 렌즈는 1.45배로 커진다. 축소를 시작하기까지 드래그 해제 90ms, 탭 200ms, 키보드 220ms, 외부 변경 240ms를 둔다. Button은 각 변에서 5px 커지며 밖에서 놓으면 취소한다. 링크에는 렌즈가 없다. 모션 줄이기에서는 양쪽 모두 렌즈를 생략한다.
- 원본은 CSS 배경 필터와 그림자를 사용한다. 네이티브에서는 같은 입력 결과와 히트 영역을 유지하고 줄무늬, 색 경계, 설정 화면에서 느린 이동과 급반전, 복귀를 각각 비교한다. ToggleList 40행과 별개로 정지 100개 및 그중 1개 드래그의 효과 켬/끔 p95를 기록한다. 60Hz 목표는 16.7ms이며 정지 후 프레임 요청도 확인한다.

## 3단계 갤러리

`cargo run --example gallery`로 실행하고 **Overlays**를 연다. 한 창에 `OverlayHost::new(window, cx)`로 호스트와 스택을 만든다. [갤러리](../examples/gallery.rs)처럼 스크롤 영역과 호스트를 같은 부모 아래에 두고 호스트를 마지막에 그린다. 키보드 순환에는 `charlotte_gpui::init`과 `Root`가 필요하다.

| 원본 | [Agent runs 예제](../examples/gallery/overlays.rs) | 자동 검사 | 남은 차이 |
| --- | --- | --- | --- |
| DropdownMenu / Default | Actions에서 Delete run 실행 | 팝업 위치, 방향키 순환, 비활성 항목 건너뛰기 | 사용자 정의 트리거, 그룹 제목, 체크·라디오 항목 지원. 하위 메뉴와 트리거 폭 애니메이션 미지원 |
| Select / Controlled, AlongsideInput | Add run의 Status에서 값을 변경 | 문자 검색과 시간 만료, 값 식별 | 그룹 제목 지원. 전용 스크롤 버튼 미지원. 긴 목록은 키보드와 휠로 이동 |
| Dialog / FormDialog | Add run에서 Agent를 입력하고 창 크기 변경 | 기본 경계 640px, 예제 경계 720px에서 하단 패널과 중앙 모달 전환, 외부 클릭 정책 | 트리거 방향으로 열고 닫기, 진행 중 반전 지원. 하단 패널 드래그 미지원 |
| AlertDialog / Destructive | Delete run 확인 창에서 취소 또는 삭제 | 외부 클릭 차단 정책 | `controlled`로 작업 완료 후 닫기 지원 |
| Table / SortAndSelect, EmptyAndLoading | Agent와 Tokens 정렬, 행 선택, Loading 전환, 전체 삭제 시 빈 상태 | 정렬 방향, 밀도별 높이, 삭제 후 포커스 대상 | 예제는 비용 열을 생략하고 로딩은 정적인 형태로 표시. 대량 행 가상화 미적용 |

Linux X11 가상 창(Xvfb, SwiftShader)에서 확인했다. Select를 연 채 Tab을 누른 뒤 문자 검색과 Enter로 Done을 선택했다. 너비를 639px와 640px로 바꿔도 입력값과 선택값이 유지됐다. Escape를 두 번 누르면 Select와 Dialog가 순서대로 닫혔다. 삭제 확인 창의 바깥 클릭은 무시됐고, 첫 행을 삭제한 직후 Enter로 다음 행 메뉴를 다시 열었다. 이 확인은 Wayland, 보조 기술과 대량 행 성능을 포함하지 않는다.

0.1.0 릴리스 빌드의 Xvfb 연속 프레임에서 메뉴가 위·아래로 열리고 닫히는 위치, Select와 두 대화상자의 진입·퇴장, 재열기와 모션 줄이기를 확인했다. 닫으면 즉시 조작 대상을 제거한다. 미리보기에는 표면과 문구, Charlotte 입력·선택 필드의 배치가 남는다. 임의의 본문, 검증 배지와 편집기 커서는 재생하지 않는다. XIM에서 Escape가 전달되기 전에 클릭이 먼저 들어오면 아직 열린 폼이 실행될 수 있다. 퇴장이 시작된 뒤 같은 버튼을 눌러도 작동하지 않았다.

### 사용자 정의 트리거와 퇴장 미리보기

`DropdownMenu`와 `Select`의 사용자 정의 트리거에 `MenuStyle { trigger_outline_radius: Some(px(20.)), keep_leading: true, ..Default::default() }`를 지정하면 키보드 포커스가 돌아올 때 반경 20px인 모양에서 2px 떨어진 곳에 전경색으로 2px 선을 그린다. `keep_leading`은 메뉴를 닫는 동안 `MenuRow::leading`의 장식도 다시 그린다. 아이콘에 진입 모션이 있다면 `MenuRow::leading_with(|closing| …)`에서 닫는 동안 정지된 그림을 반환하면 된다. 기본값은 기존 포커스 그림자와 장식을 생략한 미리보기다.

`Dialog`와 `AlertDialog`에서 `preview_content(true)`를 켜면 제목부터 하단 영역까지 마지막으로 보이던 위치와 잘림 범위에 버튼, 오류와 사용자 정의 그림을 표시한다. 기본값은 내장 제목과 동작, 입력 필드와 라벨만 표시한다.

```rust
let dialog = Dialog::new("Details")
    .preview_content(true)
    .body(|_, _| {
        dialog_picture(|| div().child("Show more"))
            .id("details")
            .on_click(|_, _, _| {})
    });
```

`dialog_picture`와 `leading` 안에는 복사한 표시 값과 그림만 둔다. 포커스와 이벤트 처리는 예제처럼 바깥에 연결해야 닫을 때 즉시 사라진다. 선택할 수 있는 문구나 민감한 내용은 `dialog_preview(live, || div().child("••••"))`처럼 별도의 그림을 제공한다. 편집기 커서와 검증 배지, 등록하지 않은 임의의 자식은 재생하지 않는다. 모션 줄이기에서는 미리보기를 그리지 않는다.

### 메뉴 너비와 열림 상태

`DropdownMenu`는 실제 행을 최대 콘텐츠 너비로 배치한다. 기본 최소 너비는 트리거 너비와 180px 중 큰 값이다. 제목, 앞쪽 요소, 표시 기호, 본문, 보조 문구, 사이 간격과 여백을 모두 포함하므로 짧은 트리거도 긴 항목을 가리지 않는다. `max_width`와 창의 가용 너비가 최소 너비보다 우선한다. `Select`는 기존처럼 트리거와 최소 너비에 맞춘다.

```rust
let menu = DropdownMenu::new("view", stack.clone())
    .style(MenuStyle {
        min_width: Some(px(200.)),
        max_width: Some(px(360.)),
        align_end: true,
        anchor_offset: gpui::point(px(0.), px(4.)),
        defer_pointer_highlight: true,
        indicator_size: Some(px(8.)),
        indicator_color: Some(theme.muted_foreground),
        ..Default::default()
    })
    .radio_item(MenuRow::new("List").secondary("Compact"), true, |_, _| {});

let field = Select::new("density", stack)
    .style(MenuStyle {
        row_height: Some(px(40.)),
        text_size: Some(px(14.)),
        text_weight: Some(FontWeight::MEDIUM),
        indicator_size: Some(px(16.)),
        ..Default::default()
    })
    .trigger_with(|open| div().child(if open { "Density ▴" } else { "Density ▾" }))
    .option("compact", "Compact");
```

`anchor_offset.x`는 오른쪽으로 움직이는 거리이고 `y`는 기본 4px에 더하는 간격이다. 위로 열리면 양수만큼 위로 이동한다. `defer_pointer_highlight`는 포인터로 열 때만 첫 강조를 미룬다. 선택 표시는 유지되며 방향키, 문자 검색과 포인터 이동으로 행을 강조한다. 키보드로 열면 기존처럼 선택 항목 또는 사용 가능한 첫 항목을 강조한다.

`BoundsObserver`는 활성 행 앞에 `MenuHighlight`를 보고한다. `MenuValue`는 앞쪽 요소와 본문을 포함하고, `MenuSecondary`와 `MenuIndicator`는 보조 문구와 실제로 그린 표시의 영역이다. 인덱스는 제목도 센다. `overlay_border: true`이면 테두리를 배치에서 분리해 `MenuSkin`과 `MenuPanel`을 측정한다. 모든 행이 라디오 항목이면 `MenuRadioGroup`도 제공한다.

`Dialog::new("Edit").corner_radius(px(32.)).squircle(true)`는 열고 닫는 동안 네제곱 초타원으로 모서리를 그린다. 하단 패널은 위쪽만 둥글다. 기본값은 중앙에서 반경 24px, 하단에서 14px인 원호다. `AlertDialog`도 같은 옵션을 받는다. `Button::shadows`, `Dialog::shadows`와 `MenuStyle::shadows`에 빈 목록을 주면 그림자가 사라진다. 생략하면 기존 그림자를 유지한다.

## 4단계 Labs

`cargo run --locked --example gallery --features labs`로 실행한다. 기본 빌드에는 Labs 탭과 `charlotte_gpui::labs` 모듈이 없다.

| 원본 | 갤러리 위치와 구현 범위 | 자동 검사 및 차이 |
| --- | --- | --- |
| ActionRow / Interactive, Disabled | Navigation의 Profile, Contact 및 Flows의 메뉴 행 | 클릭 콜백과 비활성 상태. 아이콘은 시스템 글꼴 기호로 대체 |
| Collapsible / Controlled, Disabled | Navigation의 About this preview | 열림 반전과 모션 줄이기 검사. 내장 트리거 사용 |
| Sidebar / Collapsible, Links | Navigation의 Account, Security, Workspace | 숨은 자식의 활성 상태 전파와 유효 경로 복구 검사. 패널 슬라이드, 접기, 강조 위치와 너비 전환 지원. 선택한 항목을 눌러도 채움색 유지. 패널 경로와 섹션 ID로 접기 상태 구분. 링크는 앱 콜백으로 연결 |
| CommandDrawer / Nested | Flows의 Command drawer → Settings → Profile | 중첩 경로와 뒤로 가기 검사. 진입·퇴장, 스프링 높이, 순차 페이드 지원. 동시 블러와 드래그 닫기 생략 |
| FlowDialog / Default, NonDismissible, Mobile | Flows의 Flow dialog와 Required setup | 이름 편집 후 검토 및 저장. 작은 창에서 하단 정렬. 내용 교체 시 이전 단계가 사라진 뒤 높이와 불투명도 전환 |
| StreamText / Replay | Streaming에서 Stream example로 새 응답 생성 | UTF-8 경계, 스트리밍 속도와 모션 줄이기 검사. 사용자 정의 렌더러 지원 |
| AgentRun / States, ThinkingControlled, Streaming | Streaming의 Agent run | 도구 상태, 접기, 진행 중인 텍스트 표시. 단계별 ID로 접기 상태를 구분하고 최종 노드 크기를 모든 도구에 적용한다. 미리보기 페이드는 테마 배경색 사용 |
| AgentChat / History, Queued, Streaming, JumpToLatest | Streaming의 로컬 대화와 메시지 대기열 | 입력창과 말풍선을 실측해 350ms 동안 이동하며 이전 대화를 밀어 올린다. 큰 메시지는 150ms 페이드로 표시한다. 대기 점과 스크롤 복귀를 지원한다. 줄바꿈은 GPUI가 처리하며 글자별 이동 경로와 전송 중단 시점은 React와 다를 수 있다. 승인·인용·재시도 등은 앱의 사용자 정의 행으로 구성 |
| AmbientBackground / Default, Contained | Ambient의 범위, 디버그, 모션 줄이기 스위치 | 그라데이션 텍스처 5개, 키프레임, 정지·재개 검사. 반투명 카드에 배경 블러 생략 |

Linux Xvfb와 SwiftShader에서 Navigation 및 중첩 Drawer를 열고 필수 FlowDialog의 외부 클릭과 Escape 차단, Tab과 Enter로 검토 화면 진입을 확인했다. 대화 응답을 생성하면서 위로 스크롤한 후 창 폭을 960px에서 720px로 줄였을 때 이전 메시지가 계속 보였다. Ambient에서 960 × 880 창의 연속 60회 렌더 간격 p95는 48.2ms였다. 이 값은 소프트웨어 렌더러에서 측정한 전체 뷰 갱신 간격이며 실제 GPU 시간이나 배경 효과의 추가 비용은 측정하지 않았다.

`AgentChat`은 사용자 메시지와 `metadata`를 새 답변 수에서 제외한다. `history_len`으로 지정한 앞쪽 행은 새 답변 효과를 생략한다. `ChatScrollHandle`은 보이는 첫 턴과 가려진 비율을 저장한다. 행이 늘어나거나 폭이 바뀌어도 위치를 보정한다. 긴 기록은 전체 행을 배치하며 화면 밖 대기 응답도 프레임을 요청할 수 있다. 전용 키보드 로그 스크롤과 최신 위치 클릭 후 로그 포커스 이동은 지원하지 않는다.

`tail_motion(true)`를 설정하면 새 행을 처음부터 전체 높이로 배치하고 기존 행의 위치와 새 행의 위치·불투명도를 전환한다. 기본 동작은 기존 높이 전환이다. 직접 만든 행에 `AgentReply`를 넣으면 대기부터 답변까지 같은 효과를 사용할 수 있다.

### 전송 중 마지막 행 유지

기본 전송 애니메이션은 입력창 전체에서 시작한다. `flight_from_form`에 시작 배경색을 전달하면 앞쪽 요소와 외부 여백을 제외한 내부 폼에서 시작한다. 새 사용자 메시지를 마지막 행에 놓고 `tail_motion(true)`를 켜면 이전 행이 해당 말풍선과 같은 속도로 올라간다.

```rust
let chat = AgentChat::new("thread", theme)
    .scroll_handle(&scroll)
    .tail_motion(true)
    .flight_from_form(theme.card)
    .composer(&draft, submit);
```

전송 직후 첫 렌더에서 `flight_target`으로 임시 행을 지정한다. 이후 `scroll.is_landing()`이 참인 동안 이 행을 마지막에 유지하고 새 답변은 다음 렌더로 미룬다. 전송 애니메이션이 끝나거나 중단되면 한 프레임을 추가로 요청한다. 모든 행의 ID는 서로 달라야 한다. 같은 날짜 구분선이 여러 번 나오면 각 구분선에 별도 ID를 부여한다.

### 입력창과 스크롤 위치

`AgentChat::composer_appearance`와 `ChatComposer::appearance`는 같은 설정을 받는다. 기본 안내 문구가 비어 있을 때만 별도 색을 적용한다. 글자가 들어오면 안내 문구를 제거하고 네이티브 편집기의 커서와 입력기 처리를 유지한다.

```rust
let appearance = ComposerAppearance {
    placeholder: Some(("Message".into(), theme.muted_foreground)),
    leading_gap: Some(px(4.)),
    form_padding: px(4.).into(),
    form_corners: px(16.).into(),
    focus_offset: px(-1.),
    send_shadows: Some(vec![]),
    ..Default::default()
};
let chat = chat.composer_appearance(appearance)
    .user_group("request", "Hello", false, None, Some(details.into_any_element()));
if let Some(position) = scroll.position_with_gap() {
    scroll.restore(position);
}
```

`focus_offset`은 테두리에서 두께 2px인 포커스 선의 안쪽까지의 거리다. `ComposerForm`은 앞쪽 슬롯을 제외한 폼, `EditorContent`는 요청한 여백을 포함한 텍스트 영역, `SendIcon`은 화살표 캔버스다. 기존 `Editor`는 네이티브 편집기의 전체 영역을 유지한다. `PromptGroup`은 위아래 요소와 말풍선을 한 행으로 측정한다. 전송 모션은 그 안의 `Prompt`에 도착한다.

행을 펼치기 직전에 `position_with_gap()`으로 저장한 위치를 복원하면 첫 행 위의 빈 공간도 논리 픽셀 단위로 유지한다. 기존 `position()`은 계속 가려진 비율만 저장한다.

## Input과 Textarea 재비교

동일한 [비교 화면](../examples/comparison.rs)을 Xvfb에서 라이트·다크로 캡처해 React의 빈 값·포커스·검증 실패·비활성 필드와 대조했다. Input은 20px 라벨 줄 높이, 필수 표시 2px 간격, 45px 외곽 높이와 20px 상태 아이콘을 사용한다. 상태 아이콘은 500/22 스프링, 힌트와 오류 문구는 높이 180ms·불투명도 120ms·이동 150ms로 전환한다.

Textarea는 편집기의 내장 여백을 고려해 좌우 12px, 상하 8px, 최소 높이 64px를 적용한다. 768px 미만에서는 16px/24px, 그 외에는 14px/20px로 표시한다. 우측 아래 핸들로 64px에서 124px까지 늘리고 세 줄을 입력해 자동 확장을 확인했다. `TextareaState::builder().max_rows(n)`으로 자동 확장 한도를 정할 수 있다. 기본 자동 확장은 한 줄부터 상한 없이 동작한다. 채팅 예제는 8줄로 제한한다. [조합 및 전송 결과](ime.md)에 X11 Fcitx5 검증 범위를 정리했다.

브라우저 철자 검사 밑줄, 전용 날짜·시간·색상 선택기, 글꼴 래스터화와 비활성 텍스트의 불투명도는 차이가 남는다.
