# 한글 입력과 폼 동기화

`cargo run --locked --example ime`로 단일 행 예제와 암호 필드를 연다. 앱 시작 시 `charlotte_gpui::init(cx)`를 한 번 호출하고 창마다 최상위 뷰를 `Root::new(view, window, cx)`로 감싼다. 이미 gpui-component 1.1.0을 초기화했다면 기존 Root를 유지한다. 테마 변경 시 렌더 함수 밖에서 `Theme::apply(cx)`로 커서와 선택 영역의 색을 동기화한다.

## 편집 상태

- 뷰를 만들 때 `cx.new(|cx| InputState::builder().build(window, cx))` 또는 `cx.new(|cx| TextareaState::builder().build(window, cx))`로 상태를 생성하고 같은 Entity를 보관한다. `Input`은 단일 행, `Textarea`와 `AgentChat::composer`는 여러 줄 상태만 받는다.
- 네이티브 편집기가 플랫폼의 UTF-16 범위를 변환하고 조합 영역과 실행 취소 단위를 관리한다. `selected_range(cx)`는 UTF-8 바이트 범위다. 한글이나 이모지의 글자 수로 취급하지 않는다.
- 편집 상태의 `value(cx)`에는 조합 중인 문자열도 들어갈 수 있다. 앱 모델에는 `TextEvent::Change`로 확정된 값만 반영한다. 조합 중 표시를 갱신하려면 Entity도 관찰한다. `is_composing(cx)`가 참이면 제출하지 않는다. IME가 먼저 확정한 뒤 같은 Enter를 전달하면 확정된 값을 한 번 제출할 수 있다.
- 단일 행에서는 Enter로 `TextEvent::Submit`을 받는다. 여러 줄은 기본적으로 Enter로 줄을 바꾼다. `TextareaState::builder().submit_on_enter(true)`를 선택하면 Enter로 제출하고 Shift+Enter로 줄을 바꾼다. AgentChat에는 별도의 전송 콜백이 있으므로 같은 초안을 두 경로에서 제출하지 않는다.
- `set_value`는 같은 값이면 선택과 실행 취소를 유지한다. 단일 행은 줄바꿈과 탭을 제거한 뒤 비교한다. 조합 도중 외부 값이 바뀌면 마지막 요청만 보관해 확정·취소·포커스 이탈 후 조합이 끝났을 때 적용한다. 마지막 요청이 현재 값이면 대기를 취소한다. 다른 값으로 교체하거나 필드를 비활성화하면 네이티브 실행 취소 기록이 초기화된다. [설정 폼](../examples/gallery/settings.rs)은 저장할 순간의 값을 복제하고 저장 중에도 편집을 허용한다.
- 실제로 값을 교체한 뒤에는 단일 행과 여러 줄 모두 커서가 새 값 끝에 놓인다. 여러 줄에서 `cursor(cx)`는 현재 커서의 UTF-8 바이트 위치를 반환한다. `set_selected_range(start..end, cx)`로 범위를 선택하거나 `offset..offset`으로 커서를 옮긴다. 잘못된 문자 경계에서는 선택 범위를 바깥쪽으로 확장하고 커서는 앞쪽 경계로 맞춘다.
- `TextareaState::insert(text, window, cx)`는 커서 위치에 텍스트를 넣거나 선택한 범위를 대체하고 삽입한 텍스트 끝으로 커서를 옮긴다. 일반 편집처럼 변경 시 `TextEvent::Change`를 보내고 실행 취소할 수 있다. 조합 중에는 `insert`와 `set_selected_range`가 모두 `false`를 반환하고 조합을 유지한다. [갤러리](../examples/gallery/settings.rs)의 Components 탭에서 선택과 삽입을 시험할 수 있다.
- `InputState::builder().masked(true)`는 표시를 가리고 접근성 트리에 암호 값을 제공하지 않는다. `TextEvent`의 Debug 출력은 모든 필드의 문자열을 가린다. 앱이 직접 읽는 값, 이벤트의 실제 인자와 네이티브 편집기의 실행 취소에는 원문이 필요하다. 값을 로그, 검증 오류나 힌트에 넣지 않는다. Charlotte는 별도 실행 취소 기록을 만들지 않는다.

## 표시와 검증 범위

`Input::show_check(false)`로 비어 있지 않은 값에 붙는 체크 표시만 숨길 수 있다. 검증 오류와 힌트에는 영향을 주지 않는다. `Input::min_height`와 `Textarea::min_height`는 라벨과 힌트를 제외하고 테두리를 포함한 최소 높이를 받는다. 기본값은 각각 45px와 64px다.

Textarea의 자동 확장은 한 줄에서 시작하며 기본 행 수 제한은 없다. 외곽 최소 높이는 64px다. `max_rows(n)`으로 자동 확장 상한을 지정하면 이후에는 내부에서 스크롤한다. 갤러리의 대화 입력창은 8줄을 지정한다. Input은 검증 배지에 스프링 전환을, 힌트와 오류에 높이·위치·불투명도 전환을 적용한다.

Linux Xvfb에서 네이티브 콜백으로 `Charlotte`의 `lotte`를 선택한 다음 `ㄱ`, 빈 문자열 순으로 marked text를 전달했다. 추가 확정이나 unmark 없이 편집기와 모델 모두 `Char`가 됐다. 이 순서를 실제 입력기가 보내는지는 별도 확인 대상이다. 조합 중 Enter 차단과 확정 직후 한 번 제출도 검사했다.

Xvfb와 Fcitx5 한글 입력기에서 갤러리의 Components → Edit at the caret을 확인했다. Message에 `xz`를 입력하고 왼쪽 방향키를 한 번 누른 뒤 Insert name을 눌렀다. 한글 모드에서 `gksrmf`와 공백, 영문 모드에서 `abc`를 입력해 전체 복사 결과가 `xCharlotte한글 abcz`인 것을 확인했다.

X11과 Fcitx5 한글 입력기에서 릴리스 갤러리의 AgentChat에 `gksrmf`를 입력하고 Return을 한 번 눌러 `한글`이 한 번 전송되는 것을 확인했다. 연속 입력과 Shift+Enter로 두 줄을 작성한 뒤 제출하는 경우도 확인했다. XIM이 키를 전달하기 전의 플랫폼 지연은 앱에서 추정하지 않는다. Wayland와 다른 입력기, 보조 기술의 실제 읽기 순서는 Beads `cgp-eyb`에서 별도로 추적한다.
