# 한글 입력기 선택

2단계 Input과 Textarea는 gpui-component 1.1.0의 편집 상태를 내부에서 재사용한다. 0단계에서는 예제 전용 의존성이며 라이브러리의 공개 타입에 노출하지 않는다. `cargo run --example ime`로 단일 행 예제를 연다.

- `gpui-base 1.1.0/src/input/base/state.rs`의 `replace_and_mark_text_in_range`는 플랫폼의 UTF-16 범위를 변환하고 조합 영역과 실행 취소 단위를 관리한다. `selected_range()`는 바이트 단위다. 한글이나 이모지의 글자 수로 취급하지 않는다.
- 조합 갱신은 `Change` 이벤트 없이도 Entity에 통지된다. 예제는 이를 관찰해 조합 상태와 선택 범위를 표시한다. 제출은 `PressEnter`에서 `is_composing()`이 거짓일 때만 처리한다.
- 렌더링 사이에 같은 `Entity<InputState>`를 유지한다. `set_value`는 선택과 실행 취소 기록을 초기화하므로 명시적 외부 교체에만 쓴다. 예제의 ‘예시 이름 불러오기’는 같은 값과 조합 중 요청을 무시한다. 실제 폼은 조합 도중 도착한 외부 변경을 조합 종료 후 최신 앱 상태와 다시 대조한다.
- `Input::appearance(false)`, `bordered(false)`, `focus_bordered(false)`로 외곽을 분리한다. 라벨과 테두리는 Charlotte가 소유한다. 여러 줄은 같은 기반의 `TextareaState`를 사용한다.

소스와 컴파일을 기준으로 선택했다. 실제 한글 입력기에서 조합 확정 Enter와 폼 제출이 분리되는지, 한글과 이모지를 선택한 뒤 같은 값을 다시 불렀을 때 선택이 유지되는지는 별도 확인 대상이다. Beads `cgp-eyb`로 추적한다.
