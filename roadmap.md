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

### 1. 공용 파일 정리 — Python만 남았어요

- 끝난 것
  - `Cargo.toml`: edition과 의존성 버전을 루트에 모았어요.
  - `ruff.toml`, 릴리스 workflow, `README.md`, `CLAUDE.md`: 루트에 하나씩 있어요.
  - `justfile`: 루트에서 `just jh tui`처럼 계산기별 명령을 부를 수 있어요.
- 남은 것
  - `pyproject.toml`, `uv.lock`, `.venv`를 루트에 하나로 합쳐요. `uv` 명령을 실행해 주셔야 해요.
  - 어빌리티 Python 코드를 루트 `ruff.toml`에 맞춰 다시 정리해요. (20건, 18개 파일)

### 2. 계산과 화면 나누기

- 프로그램마다 계산만 담은 core를 분리해요. 숫자 표기(억/만, 올림)도 core로 옮겨요.
- `theme`, `table`, `prompt`를 공용 TUI 코드 하나로 합쳐요.
- 주흔작과 추옵이 같이 쓰는 입력 흐름(질문 → 결과 → 수정)도 공용으로 올려요.
- 단계마다 `cargo test`가 통과하는지 확인해요.

### 3. 웹 준비

- wasm 빌드 도구를 설치해요. 필요한 명령은 이 단계에서 알려드려요.
- core를 wasm으로 빌드하고, 브라우저에서 계산이 TUI와 같은 값을 내는지 확인해요.

### 4. 웹사이트 만들기

- 공용 뼈대부터 만들어요: 테마, 입력 폼, 결과 표, 금액 표기.
- 주흔작 → 추옵 → 어빌리티 순서로 붙여요.
- 화면은 서버의 Firefox로 찍어서 확인해요. 개발 서버는 `127.0.0.1`에서만 열고, 확인이 끝나면 꺼요.

### 5. 추옵 그래프 옮기기

- matplotlib 그림 두 장을 Rust에서 SVG로 그려요.
- 웹은 그대로 보여주고, TUI는 `.svg` 파일로 저장해요.

### 6. 배포

- GitHub에 `maple-calculator`를 만들고 올려요.
- Pages 배포 workflow를 추가해요.
- 기존 저장소 세 개는 지우지 않고 보관(archive)해요. 예전 다운로드 링크가 계속 살아 있어요.

## 손이 많이 갈 것 같은 부분

- 어빌리티 계산 시간: 브라우저에서는 조금 느려질 수 있어요. 3단계에서 재 보고, 느릴 때만 따로 돌려요.
- 릴리스 workflow: GitHub에 올린 뒤 태그를 실제로 밀어 봐야 확인할 수 있어요.
