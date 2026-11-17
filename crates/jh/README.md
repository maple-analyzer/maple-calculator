# 주문의 흔적 최적 전략 계산기

주문의 흔적으로 장비를 전 횟수 성공(예: 방어구 8/0/0)시킬 때, 매 상태에서 **강화를 더 할지,
순백을 쓸지, 이노로 초기화할지**를 기대 흔적 소모량이 가장 작아지도록 골라 준다.
게임 규칙과 가정은 [docs/info.md](docs/info.md).

## 실행

```bash
just tui      # 대화형 (= uv run python main.py)
just trace 방어구 --level 160 --kind 30 --no-fever --no-half --no-ark --state 0/3/5
just trace 장갑 --level 200 --kind 15%작 --fever --half --ark --free-white 3 --free-innocent 1
just trace --help
just check    # 계산기 자체 검증
```

- TUI: 목록 질문은 `j`/`k` 위아래, Enter 선택(`l`도 됨), `h` 이전 질문. 무료 순백/이노 개수는
  숫자를 직접 입력(Enter 확인, `Esc` 이전 질문). 레벨·주문서·보너스는 큰 값이 위.
  결과 뒤에는 입력값 전체(아이템 정보 + 성공/실패)가 목록으로 나오고, 항목을 골라 바꾼 뒤
  `계산`을 누르면 화면을 지우고 새 결과를 보여 준다. 목록에서 `h`를 누르면 바꾼 값을 모두
  취소하고 결과 화면으로 돌아간다. 처음부터 다시 입력도 가능.
- CLI 필수 인자: `--level`, `--kind`, `--fever/--no-fever`, `--half/--no-half`, `--ark/--no-ark`.
- `--kind`는 확률이 아니라 주문서 종류(`30`, `30%`, `30%작`). 피버 중 30%작의 실제 성공률은
  `data/prob.csv`의 `O` 행 값.
- 첫 인자는 부위: `방어구`, `장갑`, `모자`, `무기` (`data/parts.csv`의 행).

## 구조

```
main.py          진입점: tui / trace / check
data/            게임 수치 CSV (성공률, 부위별 비용표, 특별한 주문서, 강화 횟수, 보너스)
docs/info.md     게임 규칙 정리와 계산 모델의 가정
scroll/
  data.py        CSV 로딩
  config.py      아이템 설정 → 계산 파라미터 (반값 올림 등)
  solver.py      최적 전략 계산 (MDP, 정책 반복)
  report.py      화면에 보여 줄 값 계산
  display.py     rich 출력 (Catppuccin Mocha)
  cli.py / tui.py  CLI 인자 / questionary 대화형
  checks.py      닫힌 해, 규칙 비교, 몬테카를로 검증
  simulate.py    몬테카를로 (검증용)
  theme.py       색 팔레트
```
