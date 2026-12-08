# 로드맵

추옵 · 주흔작 · 어빌리티 계산기를 한 저장소에서 관리하고, 웹사이트로도 쓸 수 있게 만들어요.

## 정한 것

- 저장소는 `maple-calculator` 하나로 합쳐요.
- TUI는 그대로 두고, 웹은 같은 계산 코드를 가져다 써요.
- 사용자가 쓰는 기능은 전부 Rust로 만들어요. Python은 검증과 개발 도구에만 써요.
- 릴리스는 프로그램별로 따로 내요. 태그는 `jh-v0.1.3`처럼 이름을 앞에 붙여요.
- 웹사이트는 GitHub Pages에 올리고, 테마는 Catppuccin Mocha, 강조색은 Blue예요.
- 설치와 의존성 추가는 Claude가 명령을 제안하고, 직접 실행해요.
- 웹 화면은 Vite + TypeScript로 만들어요. React 같은 프레임워크는 쓰지 않아요.
- 개발 서버는 `127.0.0.1`에서 검증할 때만 잠깐 켜요.
- Python 설정은 루트 `pyproject.toml` 하나로 합쳐요. JAX(CUDA)는 필요할 때만 설치되는 그룹으로 빼요.
- 새 `Cargo.toml`은 손으로 쓰지 않고 `cargo new`, `cargo add` 명령으로 만들어요.

## 단계

### 0. 저장소 합치기 — 끝났어요

- 세 저장소의 커밋 기록을 `crates/chuop`, `crates/jh`, `crates/ability`로 가져왔어요.
- Cargo workspace로 묶었어요. `Cargo.lock`, `rustfmt.toml`, 릴리스 설정은 루트에 하나만 있어요.
- 데모 GIF는 `docs/demo/`에 모았고, `just demo-gif <이름>`으로 다시 찍어요.

### 1. 공용 파일 정리 — 끝났어요

- `Cargo.toml`: edition과 의존성 버전을 루트에 모았어요.
- `pyproject.toml`, `uv.lock`, `.venv`: 루트에 하나예요. JAX는 `sim` 그룹이에요.
- `ruff.toml`, 릴리스 workflow, `README.md`, `CLAUDE.md`: 루트에 하나씩 있어요.
- `justfile`: 루트에서 `just jh tui`처럼 계산기별 명령을 불러요.

### 2. 계산과 화면 나누기 — 끝났어요

- 계산은 `crates/<이름>`, 화면은 `apps/<이름>-tui`로 나눴어요.
- `crates/maple-tui`에 공용 TUI 코드가 한 벌만 있어요.
  - `theme`, `table`, `prompt`: 세 프로그램이 같이 써요.
  - `form`: 주흔작과 추옵의 입력 흐름(질문 → 결과 → 수정)이에요.
- 숫자 표기(억/만, 올림)는 계산 쪽 `format`에 있어요. 웹과 TUI가 같은 글자를 보여줘요.
- 계산 쪽은 파일도 터미널도 건드리지 않아요. 그대로 wasm으로 빌드할 수 있어요.

### 3. 웹 준비 — 끝났어요

- `crates/maple-wasm`이 계산 crate 세 개를 wasm 모듈 하나로 묶어요. `just wasm`으로 빌드해요.
- `just wasm-check`가 같은 입력 수백 개를 native와 wasm에서 돌려 결과 글자를 비교해요. 세 계산기 모두 똑같아요.
- 데모 입력으로 TUI 화면의 숫자와도 맞춰 봤어요.
- 어빌리티 계산은 목표 1,140가지 중 가장 느린 것도 wasm에서 약 30ms예요(native와 같아요). 페이지를 열고 첫 계산만 약 55ms예요. 따로 돌릴 필요가 없어요.
- 지금 내보내는 함수는 확인용 글자 출력이에요. 화면에 쓸 함수는 4단계에서 만들어요.

### 4. 웹사이트 만들기 — 끝났어요

- `web/`에 Vite + TypeScript 프로젝트가 있어요. `just web`으로 빌드해요.
- 공용 뼈대: Mocha 테마, 탭, 입력 폼, 결과 표. 세 페이지가 같은 코드를 써요.
- 주흔작 · 추옵 · 어빌리티 페이지가 모두 붙었어요.
- 화면에 나오는 문구와 숫자는 전부 계산 crate의 `view`가 써요. TUI와 웹이 같은 글자를 보여주고, 문구는 한 곳만 고치면 돼요.
- `just web-check`가 서버의 Firefox로 페이지 글자와 화면을 뽑아요. `127.0.0.1`에서만 열고, 끝나면 꺼요.
- 데모 입력으로 세 페이지의 값이 TUI 화면과 같은 걸 확인했어요.

### 5. 추옵 그래프 옮기기 — 끝났어요

- matplotlib 그림 두 장을 Rust(`crates/chuop/src/chart.rs`)가 SVG로 그려요. 외부 라이브러리는 쓰지 않아요.
- 웹은 결과 아래에 그대로 보여주고, TUI는 `그래프 저장` 메뉴로 `out/curve.svg`, `out/uses.svg`를 저장해요.
- 그림은 계산 결과에서 바로 그려요. 사용자용 CSV 저장 메뉴와 `plot/`은 지웠어요.
- CSV 내보내기(`export`)는 검증(`verify/`)용으로만 남겼어요.
- matplotlib은 `pyproject.toml`에서 뺐어요.
- 두 번째 그림은 누적 확률 곡선이에요. 가로 막대로 바꿔 봤다가 되돌렸어요.
- 두 그림 모두 검환불로 목표를 99% 확률로 달성하는 횟수에서 잘라요. 목표 근처가 크게 보여요.
- 범례 상자를 없애서, 글자 폭을 어림하지 않아도 되게 했어요.
- 색상표는 `theme/mocha.css` 한 파일에만 있어요. 웹은 그대로 가져오고, TUI와 그림은 `crates/maple-theme`이 컴파일할 때 읽고, 데모 GIF 스크립트도 이 파일을 읽어요.
- 예전 Python 그림에 나오던 숫자를 테스트에 적어 두고, 새 그림이 같은 숫자를 내는지 확인해요.
- `just wasm-check`가 그림 글자까지 native와 wasm에서 같은지 비교해요.

### 6. 배포

- GitHub에 `maple-calculator`를 만들고 올려요.
- Pages 배포 workflow를 추가해요.
  - GitHub 쪽 빌드 서버에 wasm 타깃과 `wasm-bindgen`을 설치해야 해요. 연구실 서버에는 아무것도 설치하지 않아요.
- 기존 저장소 세 개는 지우지 않고 보관(archive)해요. 예전 다운로드 링크가 계속 살아 있어요.

## 손이 많이 갈 것 같은 부분

- 릴리스 workflow: GitHub에 올린 뒤 태그를 실제로 밀어 봐야 확인할 수 있어요.
