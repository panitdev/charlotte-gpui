# 변경 기록

버전은 [ZeroVer](https://0ver.org/)를 따른다. 자세한 규칙은 [README](https://github.com/panitdev/charlotte-gpui#버전-정책)에 있다.

## 0.1.0 (2026-12-27)

첫 공개 버전. GPUI 0.3.0을 사용한다.

- **기본 컴포넌트 11종:** Card, Label, Button, Checkbox, Switch, Input, Textarea, DropdownMenu, Select, Dialog 및 AlertDialog, Table. 라이트·다크 테마, Liquid Glass 효과와 모션 줄이기를 포함한다.
- **실험 컴포넌트 9종:** ActionRow, Collapsible, Sidebar, CommandDrawer, FlowDialog, StreamText, AgentRun, AgentChat, AmbientBackground. 기본값이 꺼진 `labs` 기능으로 켠다.

### 알려진 차이

- DropdownMenu는 단일 단계 명령만 지원한다. 하위 메뉴와 체크·라디오 그룹은 없다. Select의 그룹도 없다.
- Liquid Glass는 직접 그리는 표면만 굴절한다. 임의의 창 배경은 읽지 않는다.
- 컴포넌트별 차이는 [비교 자료](https://github.com/panitdev/charlotte-gpui/blob/main/docs/reference.md)에 있다.

### 검증 환경

Linux에서 자동 테스트를 실행하고 X11 가상 창에서 주요 동작을 확인했다. Wayland 실기기, 한글 IME 조합, 보조 기술의 읽기 순서와 렌즈의 전체 프레임 비용은 아직 확인하지 않았다.
