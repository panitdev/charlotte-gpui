# 변경 기록

버전은 [ZeroVer](https://0ver.org/)를 따른다. 자세한 규칙은 [README](https://github.com/panitdev/charlotte-gpui#버전-정책)에 있다.

## Unreleased

- **포커스와 퇴장** — `MenuStyle::trigger_outline_radius`로 사용자 정의 트리거의 포커스 선을 모양에 맞추고 `keep_leading`으로 메뉴를 닫는 동안 앞쪽 그림을 유지한다. 대화상자는 `preview_content(true)`와 `dialog_picture`, `dialog_preview`로 직접 그린 내용도 퇴장 중에 표시할 수 있다. 입력과 포커스는 닫는 즉시 돌려준다.

- **Labs** — `AgentChat::flight_from_form`으로 전송 애니메이션을 내부 폼에서 시작할 수 있다. `tail_motion(true)`와 함께 쓰면 마지막 말풍선과 앞쪽 행이 같은 곡선을 따라 올라간다. `ChatScrollHandle::is_landing`으로 전송 애니메이션이 끝날 때까지 새 답변 표시를 미룰 수 있다.
- **너비 수정** — DropdownMenu는 트리거와 기본 최소 너비에 더해 가장 긴 행의 실제 너비를 반영한다. 앞쪽 요소, 표시 기호, 보조 문구와 간격도 포함한다.
- **메뉴와 선택** — `MenuStyle`로 너비 범위, 정렬과 간격, 행 높이, 글꼴, 표시와 그림자를 조절할 수 있다. 포인터로 연 메뉴의 첫 강조를 미룰 수 있다. `Select::trigger_with`는 열림 상태를 전달한다.
- **표면** — Dialog와 AlertDialog의 원호 반경과 초타원 모서리, 버튼과 대화상자의 그림자를 지정할 수 있다.
- **Labs** — `ComposerAppearance`로 안내 문구 색, 내부 폼, 포커스 선과 전송 버튼 그림자를 설정한다. `user_group`으로 말풍선 앞뒤 요소를 한 행에 묶고 `position_with_gap`으로 첫 행 위의 빈 공간을 보존할 수 있다.
- **측정** — 메뉴 배경과 패널, 라디오 그룹, 활성 행, 선택값과 보조 문구, 표시 기호, 입력 폼과 텍스트 영역, 전송 아이콘, 사용자 메시지 그룹을 추가했다. [사용 예](docs/reference.md)

- **입력** — 여러 줄 편집기의 값을 교체하면 커서가 새 값의 끝으로 이동한다. `TextareaState`에 커서 조회, 범위 선택과 삽입을 추가했다. 조합 중에는 선택과 삽입을 거부한다. Input의 체크 표시를 숨기거나 두 입력 필드의 최소 높이를 지정할 수 있다.
- **Labs** — `ChatStyle`, `BubbleStyle`, `ComposerStyle`로 대화와 입력창을 꾸밀 수 있다. 사용자 메시지 선택, 입력창 앞의 행과 내부 요소, 독립형 `ChatComposer`와 `AgentReply`를 지원한다. `tail_motion(true)`는 새 행 전체를 처음부터 배치해 위로 이동시키며 표시한다. 전송 대상 ID와 최신 위치 버튼을 지정할 수 있다. 끝을 따라가는 중에는 앞쪽 행이 커져도 끝을 유지한다.
- **버튼과 메뉴** — `ButtonStyle`로 테두리, 여백, 높이와 비활성 표시를 바꿀 수 있다. DropdownMenu와 Select에 사용자 정의 트리거, 접근성 이름, 그룹 제목, 아이콘과 보조 문구를 추가했다. 메뉴에서 라디오와 체크 항목을 지원한다.
- **대화상자** — `DialogHandle`로 비동기 작업 중 닫기를 막고 오류를 표시하거나 직접 닫을 수 있다. `DialogStyle`과 사용자 정의 제목·하단 영역, 포커스에 따른 스크롤을 지원한다.
- **측정** — `BoundsObserver`로 대화, 메뉴, Select, 대화상자 내부 요소의 창 좌표와 크기를 받을 수 있다.

## 0.1.0 (2026-12-27)

첫 공개 버전. GPUI 0.3.0을 사용한다.

- **기본 컴포넌트 11종**은 Card, Label, Button, Checkbox, Switch, Input, Textarea, DropdownMenu, Select, Dialog 및 AlertDialog, Table이다. 라이트·다크 테마, Liquid Glass 효과와 모션 줄이기를 포함한다.
- **실험 컴포넌트 9종**은 ActionRow, Collapsible, Sidebar, CommandDrawer, FlowDialog, StreamText, AgentRun, AgentChat, AmbientBackground다. 기본값이 꺼진 `labs` 기능으로 켠다.

### 통합과 동작

- 공개 Root는 gpui-component 1.1.0과 공유한다. 확장 가능한 설정과 이벤트에는 `non_exhaustive`를 적용했다. 작은 크기는 `.size(…::Sm)`으로 지정한다.
- `InputState`와 `TextareaState`를 구분한다. 암호 표시, 조합 취소 후 모델 동기화, 여러 줄 Enter 제출과 Shift+Enter 줄바꿈을 지원한다.
- 메뉴·Select·대화상자는 트리거 위치를 기준으로 전환한다. 닫는 순간 포커스와 입력을 넘기고 퇴장 중 동작을 차단한다. 모션 줄이기에서는 즉시 전환한다.
- `set_labels`로 영어 기본 문구를 바꿀 수 있다. 갤러리에 한국어 예제를 포함한다.
- Labs는 단계별 ID와 패널별 섹션 상태를 사용한다. 선택한 사이드바 항목을 눌러도 배경색을 유지한다. AgentChat은 답변만 집계하고 이력 로드와 턴별 위치 복원을 지원한다.

### 알려진 차이

- DropdownMenu는 단일 단계 명령만 지원한다. 하위 메뉴와 체크·라디오 그룹은 없다. Select의 그룹도 없다.
- Liquid Glass는 직접 그리는 표면만 굴절한다. 임의의 창 배경은 읽지 않는다.
- 닫힌 대화상자의 임의 본문은 즉시 제거한다. 퇴장 중에는 필드 미리보기와 표면만 그린다. 대화 기록은 전체 행을 배치하며 긴 이력은 가상화하지 않는다.
- 컴포넌트별 차이는 [비교 자료](https://github.com/panitdev/charlotte-gpui/blob/main/docs/reference.md)에 있다.

### 검증 환경

Linux에서 자동 테스트를 실행하고 X11 가상 창에서 릴리스 연속 프레임과 Fcitx5 한글 전송을 확인했다. Wayland 실기기, 다른 입력기, 보조 기술의 읽기 순서와 실제 GPU 프레임 비용은 아직 확인하지 않았다.
