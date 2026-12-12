# 주문서 최적 전략 계산기

주문서로 장비를 강화할 때, 매 상태에서 **강화를 더 할지, 순백을 쓸지, 이노로 초기화할지** 골라 줘요.
두 가지 강화를 다뤄요.

- **주흔작**: 주문의 흔적으로 전 횟수 성공(예: 방어구 8/0/0)을 노려요. 기준은 기대 흔적 소모량이
  가장 작아지는 쪽이에요. 주흔 1개 가격을 넣으면 메소로도 보여 줘요.
- **놀긍작**: 놀라운 긍정의 혼돈 주문서로 스탯 효율(예: STR 1, 공격력 3)을 곱한 점수가 목표 이상이
  되게 해요. 기준은 기대 메소 비용이 가장 작아지는 쪽이에요. 순백과 이노는 주흔 1개 가격으로 셈해요.
  행동표의 `37↑` 칸은 "현재 점수가 37 이상이면 계속, 아래면 이노"라는 뜻이에요. 무기는 계산하지
  않아요. 지금은 [웹사이트](https://maple-analyzer.github.io/maple-calculator/#/scroll)에서만 쓸 수 있어요.

게임 규칙과 계산 가정은 [docs/info.md](docs/info.md)에, 놀긍작 계산 모델은 [docs/chaos.md](docs/chaos.md)에
정리돼 있어요.

## 받아서 실행하기

[Releases](https://github.com/maple-analyzer/maple-calculator/releases?q=scroll)에서 최신 버전을 받아 주세요.
터미널 프로그램은 주흔작만 계산해요. 이름이 `주문서`로 바뀐 뒤 첫 `scroll-v*` 릴리스가 나오기 전까지는
[`jh` 릴리스](https://github.com/maple-analyzer/maple-calculator/releases?q=jh)의 `jh-optimizer`가 최신이에요.
사용법은 아래와 같고, 파일 이름만 `jh-optimizer`로 바꿔 읽으면 돼요.

**Windows**

`scroll-optimizer.exe`를 더블클릭하면 터미널 창이 뜨면서 바로 실행돼요. 서명이 없는 exe라서 처음에
SmartScreen 경고가 뜰 수 있어요. 그럴 땐 `추가 정보` → `실행`을 눌러 주세요.

**macOS (Apple Silicon)**

`scroll-optimizer`를 받은 뒤, 처음 한 번만 터미널에서 아래 명령을 실행해 주세요. 브라우저로 받은
파일은 실행 권한이 빠져 있고, 서명이 없어서 macOS가 막아 두기 때문이에요.

```bash
cd ~/Downloads
chmod +x scroll-optimizer
xattr -d com.apple.quarantine scroll-optimizer
./scroll-optimizer
```

`~/.local/bin`처럼 PATH에 있는 폴더로 옮겨 두면 어디서든 `scroll-optimizer`만 입력해서 실행할 수
있어요. Intel 맥은 지원하지 않아요.

## 사용법

- 목록 질문은 `j`/`k`(또는 화살표)로 움직이고, Enter로 골라요(`l`도 돼요). `h`를 누르면 이전
  질문으로 돌아가요. 한글 입력 상태라 `h`가 안 먹을 땐 `←`나 `Esc`를 눌러도 돼요.
- 무료 순백/이노 개수는 0~50 사이 숫자로 직접 입력해요. Enter로 확인하고, `Esc`를 누르면 이전 질문으로
  돌아가요.
- 레벨·주문서·보너스는 큰 값이 위에 있어요.
- 결과 아래에는 입력값 전체(아이템 정보 + 성공/실패)가 목록으로 나와요. 항목을 골라 바꾸고
  `계산`을 누르면 화면을 지우고 새 결과를 보여 줘요. 목록에서 `h`를 누르면 바꾼 값이 모두
  취소되고 결과 화면으로 돌아가요. 처음부터 다시 입력할 수도 있어요.
- `Ctrl+C`를 누르면 언제든 종료돼요.

## 개발

```bash
just tui      # cargo run --release
just check    # cargo test --release (Python 시절 결과와 일치, 닫힌 해, 전수 계산, 몬테카를로)
just format   # cargo fmt + clippy
```

로컬에서는 Linux용만 빌드해요. `scroll-v0.1.3` 같은 태그를 push하면 GitHub Actions가 Windows와
macOS(Apple Silicon)용 실행 파일을 빌드해서 **draft 릴리스**를 만들어 줘요. 여기에 패치노트를
붙여서 공개하면 돼요.

## 구조

```
src/                              계산 (터미널을 건드리지 않아요)
  data.rs        CSV 로딩 (data/*.csv를 실행 파일에 포함)
  config.rs      아이템 설정 → 계산 파라미터 (반값 올림, 놀긍작 점수 단위 등)
  solver.rs      주흔작 최적 전략 계산 (MDP, 정책 반복)
  chaos.rs       놀긍작 최적 전략 계산 (점수까지 상태에 넣은 MDP)
  report.rs      화면에 보여 줄 값 계산
  view.rs        화면에 쓰는 글자 (TUI와 웹이 같이 씀)
  format.rs      숫자 표기 (억/만, 소수)
../../apps/scroll-tui/src/        실행 파일 scroll-optimizer
  main.rs        진입점 (인자 없이 TUI 실행)
  display.rs     결과 출력
  tui.rs         대화형 흐름
../maple-tui/src/                 계산기들이 같이 쓰는 TUI 코드
  theme.rs       색 팔레트 (Catppuccin Mocha)
  table.rs       표 그리기 (한글 폭 맞춤)
  prompt.rs      crossterm 목록 / 숫자 입력
tests/
  parity.rs         Python 구현과 결과 일치 (parity/cases.rs는 Python에서 생성)
  solver_checks.rs  닫힌 해, 규칙 비교, 몬테카를로 검증
  chaos_checks.rs   놀긍작: 전수 가치 반복, 주흔작 solver와 일치, 몬테카를로, 행동표 모양
examples/
  chaos_bench.rs    놀긍작 계산 시간 재기
data/            게임 수치 CSV
docs/info.md     게임 규칙 정리와 계산 모델의 가정
docs/chaos.md    놀긍작 계산 모델
```
