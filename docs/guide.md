# ssh_rune 소스 가이드 (Rust · Rune 처음인 사람용)

## 1. 프로그램이 하는 일

설정 파일(`ssh_rune.toml`)에 적어 둔 서버에 SSH 로 접속해서

- 입력한 **명령**을 실행하고 결과를 보여 준다 (↑/↓ 로 이전 명령 불러오기, **Ctrl+C** 로 실행 중인 명령 중단),
- `scripts/` 폴더의 **셸 스크립트**를 골라 실행하고 결과를 보여 준다,
- 설정에 등록한 **자주 쓰는 명령**을 결과 오른쪽 목록에서 눌러 명령 입력칸에 채운다,
- 입력한 명령을 **새 터미널 창**에서 실행한다 (`Open in terminal`: 그 서버에 따로 접속해 실행하고, 접속이 남아 그 창에서 이어서 입력한다),
- 로컬 **파일을 서버의 홈 디렉터리에 업로드**한다.

화면은 위에서 아래로 이렇게 생겼다.

| 영역 | 내용 |
| --- | --- |
| 머리글 | 제목, 설정 파일 경로, `Theme` 버튼(System → Dark → Light), `Reload config` 버튼 |
| 접속 상자 | `Host` 선택 상자, `User`, `Password`, `Accept new host key`, `Connect` 버튼, 접속 상태 |
| 실행 상자 | `Command` 입력칸, `Run`, `Open in terminal`, `Script` 선택 상자, `Upload file…` |
| 결과 | 실행한 것마다 제목, 상태 배지(`Running…`, `Exit 0` …), 출력. 실행 중이면 `Interrupt (Ctrl+C)`, `Stop (disconnect)` 버튼. 오른쪽에 등록 명령(`Commands`) 목록 |
| 접속 로그 | 접속 과정과 ssh 메시지 |

이 프로그램은 SSH 를 직접 구현하지 않는다. Windows 에 기본으로 들어 있는 `ssh.exe`, `scp.exe` 를
**자식 프로세스로 실행**하고, 그 입출력을 파이프로 주고받는다.

---

## 2. 준비와 실행

### 2.1 실행

```sh
cd D:\workspace\ws_rust\ssh_rune
cargo run                    # 빌드하고 실행 (디버그 빌드)
cargo build --release        # 배포용 빌드: target\release\ssh_rune.exe
cargo test                   # 테스트 실행
```

- **첫 빌드는 오래 걸린다** (수 분). Rune 과 그래픽 관련 라이브러리를 내려받아 컴파일하기 때문이다.
  두 번째부터는 바뀐 부분만 다시 컴파일한다.
- 디버그 빌드는 콘솔 창이 함께 뜨고, 릴리스 빌드는 창만 뜬다 (뒤의 `windows_subsystem` 참고).

### 2.2 설정 파일

`ssh_rune.toml` ([TOML](https://toml.io/ko/) 형식).

```toml
[ui]                       # 화면 (선택)
theme = "dark"             # "system"(운영체제 설정, 기본) | "dark" | "light"

[defaults]                 # 호스트에 값이 없을 때 쓰는 기본값
user = "manager"
timeout = 10

[[hosts]]
name = "server-41"
host = "10.226.22.41"
description = "server from the port_chk run config"

[[scripts]]
label = "Disk usage"
file = "disk.sh"
description = "usage per filesystem (tmpfs excluded)"

[[commands]]               # 결과 오른쪽 목록: title 을 누르면 command 가 입력칸에 채워진다
title = "Memory"
command = "free -h"
```

프로그램은 설정 파일을 **환경 변수 `SSH_RUNE_CONFIG` → 현재 폴더 → 실행 파일이 있는 폴더와 그 위 폴더들** 순서로 찾는다.

---

## 3. 폴더 구조

```
ssh_rune/
├── Cargo.toml        프로젝트 설명서: 이름, 의존 라이브러리(crate)
├── Cargo.lock        실제로 쓴 라이브러리 버전 (자동 생성, 고치지 않는다)
├── build.rs          빌드 전에 실행: assets/icon.ico 를 실행 파일 아이콘으로 넣는다
├── assets/icon.ico   프로그램 아이콘 (바꾸려면 이 파일만 교체하고 다시 빌드)
├── ssh_rune.toml     이 프로그램의 설정: 호스트, 스크립트 목록
├── scripts/          서버에서 실행할 셸 스크립트
├── docs/guide.md     이 문서
└── src/
    ├── main.rs           프로그램 시작점 (비밀번호 답하기, 아이콘, app::run)
    ├── app.rs            화면 앱의 바탕: 상태 State, 결과 항목 Entry, 세션 이벤트 적용, 창 띄우기
    ├── app/
    │   ├── actions.rs    사용자 동작: 버튼·키·입력칸 핸들러
    │   ├── view.rs       화면 만들기: 상태 → 요소 트리
    │   ├── widgets.rs    여러 곳에서 쓰는 화면 조각 (버튼, 입력칸, 카드 …)
    │   └── scenes.rs     헤드리스 미리보기 장면 (--scene)
    ├── ssh.rs            SSH 세션: 접속, 작업 차례, 출력 나누기
    ├── ssh/
    │   ├── remote.rs     원격 sh 에 보내는 셸 코드 (준비, 작업 요청, Ctrl+C 감시자)
    │   ├── command.rs    ssh / scp 명령과 공통 옵션, 비밀번호 답하기
    │   ├── terminal.rs   새 터미널 창 (Open in terminal)
    │   └── upload.rs     scp 로 파일 올리기
    ├── ansi.rs           출력의 ANSI 색 코드 → 글자와 색 구간
    └── config.rs         설정 파일 읽기와 검사
```

`Cargo.toml` 의 핵심 부분:

```toml
[dependencies]
getrandom = "0.3"                                   # 운영체제 난수
serde = { version = "1", features = ["derive"] }    # 데이터 ↔ 구조체 변환
toml = "1"                                          # TOML 읽기
rune = { git = "https://github.com/anomalyco/rune", rev = "db60aab…", features = ["native-file-dialog"] }
rune-kit = { git = "https://github.com/anomalyco/rune", rev = "db60aab…", default-features = false }

[patch.crates-io]   # Rune 이 요구하는 패치 목록 (Rune 버전을 올릴 때 rev 를 함께 바꾼다)
winit = { git = "https://github.com/anomalyco/rune", rev = "db60aab…" }
# …
```

- Rune 은 아직 정식 출시 전이라 crates.io 가 아니라 **GitHub 의 특정 커밋(rev)** 을 가져다 쓴다.

---

## 4. 이 코드를 읽는 데 필요한 Rust 기초

### 4.4 구조체 `struct` 와 메서드 `impl`

```rust
struct Entry {
    id: u64,           // u64: 부호 없는 64비트 정수
    kind: Kind,
    title: String,
    output: String,
    truncated: bool,
    status: Status,
}

impl Entry {
    fn append(&mut self, line: &str) {   // &mut self: 자기 자신을 고칠 수 있는 메서드
        // …
        self.output.push_str(line);
    }
}
```

`struct` 는 클래스의 데이터 부분, `impl` 은 메서드 부분이다. 상속은 없다.

### 4.5 열거형 `enum` 과 `match`

```rust
enum Status {
    Running,
    Exit(i32),     // 값을 품은 변형: 종료 코드
    Aborted,
    Failed,
}

let (status, color) = match e.status {
    Status::Running if waiting => ("Queued".to_string(), t.text_secondary),
    Status::Running => ("Running…".to_string(), t.text_secondary),
    Status::Exit(0) => ("Exit 0".to_string(), tok::accent(4, dark)),
    Status::Exit(code) => (format!("Exit {code}"), red(dark)),
    Status::Aborted => ("Aborted".to_string(), tok::accent(3, dark)),
    Status::Failed => ("Failed".to_string(), red(dark)),
};
```

- Rust 의 `enum` 은 각 경우가 **값을 품을 수 있다** (`Exit(i32)`).
- `match` 는 switch 와 비슷하지만 **모든 경우를 다뤄야** 컴파일된다. 새 경우를 추가하면 처리하지 않은 곳을 컴파일러가 알려 준다.
- `if waiting` 처럼 조건(가드)을 붙일 수 있고, 위에서부터 처음 맞는 줄이 선택된다.

### 4.6 "없을 수도 있음" `Option`, "실패할 수도 있음" `Result`

Rust 에는 `null` 도 예외(exception)도 없다. 대신 두 가지 enum 을 쓴다.

| 타입 | 경우 | 쓰임 |
|---|---|---|
| `Option<T>` | `Some(값)` / `None` | 고른 호스트가 없을 수도 있다: `host: Option<String>` |
| `Result<T, E>` | `Ok(값)` / `Err(오류)` | 설정 파일 읽기가 실패할 수도 있다: `Result<Config, String>` |

```rust
fn target(&self) -> Result<(Target, String), String> {
    let cfg = self.config.as_ref().map_err(Clone::clone)?;
    let host = self.host.as_deref().and_then(|n| cfg.host(n)).ok_or("Choose a host")?;
    // …
    Ok((target, host.address(&user)))
}
```

- **`?` 연산자**: `Err` 이면 그 자리에서 함수를 끝내고 그 오류를 돌려준다. `Ok(v)` 이면 `v` 를 꺼낸다.
  "실패하면 위로 던진다" 와 비슷하다.
- `ok_or("…")`: `Option` 이 `None` 이면 그 문구로 된 `Err` 로 바꾼다.
- `and_then`, `map`, `filter` 같은 메서드로 `Option` 을 이어서 처리한다.
- `if let Some(e) = s.entry_mut(id) { … }`: 값이 있을 때만 실행한다.
- `let Some(e) = s.entry_mut(id) else { return };`: 값이 없으면 바로 빠져나간다.

### 4.7 소유권과 빌림: `&`, `&mut`

Rust 의 가장 독특한 규칙이다. **값의 주인은 하나**이고, 다른 곳에서는 **빌려서** 쓴다.

| 표기 | 뜻 |
|---|---|
| `x` | 값을 **넘긴다** (이제 넘겨받은 쪽이 주인. 원래 변수는 더 못 쓴다) |
| `&x` | **읽기만** 하게 빌려준다. 동시에 여러 곳에 빌려줄 수 있다 |
| `&mut x` | **고치게** 빌려준다. 그동안은 다른 누구도 빌릴 수 없다 |

```rust
fn view(s: &State, cx: &mut Cx<State>) -> El { … }   // 화면 그리기: 상태는 읽기만
fn run_command(s: &mut State, tx: &mut Tx) { … }     // 버튼 동작: 상태를 고친다
```

컴파일 오류 `cannot borrow ... as mutable because it is also borrowed as immutable` 는 이 규칙을 어겼다는 뜻이다.
보통 **읽어 둘 값을 먼저 꺼내 두고(복사/clone), 그다음 고치면** 해결된다. 예: `State::target` 에서 필요한 값을 먼저 모은 뒤 `connect` 에서 `self.generation += 1` 을 한다.

`.clone()` 은 값을 복사해서 새 주인을 만든다. 복사 비용이 있으니 필요할 때만 쓴다.

### 4.8 클로저 (이름 없는 함수)

```rust
.on_press(|s: &mut State| s.accept_new_host_key = !s.accept_new_host_key)
```

`|인자| 본문` 이 클로저다 (JavaScript 의 `(s) => …`). `move |…|` 는 바깥 변수를 **클로저 안으로 가져간다**.
다른 스레드에서 실행될 클로저에는 `move` 가 필요하다.

### 4.9 모듈과 가져오기: `mod`, `use`

```rust
mod app;         // src/app.rs 를 이 프로그램의 일부로 넣는다
mod ssh;         // src/ssh.rs (그 안의 `mod remote;` 는 src/ssh/remote.rs)

use crate::ssh::{Auth, Event, Job, Session, Target};   // 이름을 짧게 쓰려고 가져온다
```

다른 모듈에서 쓰게 하려면 앞에 `pub` 을 붙인다 (`pub fn upload(…)`). `pub` 이 없으면 그 모듈과 **그 하위 모듈**
안에서만 보인다. 그래서 `app/view.rs` 는 `app.rs` 의 `State` 필드를 그대로 읽고, 형제 모듈의 함수는
`pub(super)` (부모 모듈 안에서 보임) 로 열어 둔 것만 쓴다.

### 4.10 `derive` 와 속성

```rust
#[derive(Clone)]               // .clone() 을 자동으로 만들어 준다
pub struct Target { … }

#[derive(Deserialize)]         // TOML 같은 데이터를 이 구조체로 읽는 코드를 자동으로 만든다
#[serde(deny_unknown_fields)]  // 모르는 키가 있으면 오류 (오타 잡기)
pub struct Config { … }
```

`#[...]` 는 컴파일러나 라이브러리에 주는 지시다. 파일 맨 위의 `#![...]` 는 프로그램 전체에 적용된다.

```rust
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
```

"Windows 의 릴리스 빌드에서는 콘솔 창 없이 GUI 프로그램으로 만든다" 는 뜻이다.

### 4.11 매크로: 이름 끝의 `!`

`format!`, `vec!`, `println!`, `matches!` 처럼 `!` 가 붙은 것은 함수가 아니라 **매크로**(코드를 만들어 내는 코드)다.
쓰는 법은 함수와 거의 같다. `matches!(e.status, Status::Running)` 는 "이 값이 이 모양인가" 를 `bool` 로 돌려준다.

### 4.12 스레드와 공유: `thread::spawn`, `Arc`, `Mutex`, `mpsc`

SSH 응답을 기다리는 동안 화면이 멈추면 안 되므로, 기다리는 일은 **다른 스레드**에서 한다.

| 도구 | 뜻 |
|---|---|
| `thread::spawn(move || { … })` | 새 스레드에서 클로저를 실행 |
| `Arc<T>` | 여러 스레드가 **함께 가지는** 값 (참조 카운트). `.clone()` 해도 값은 하나 |
| `Mutex<T>` | 한 번에 한 스레드만 **고치게** 잠그는 상자. `.lock()` 으로 연다 |
| `AtomicBool` | 잠금 없이 여러 스레드가 읽고 쓰는 `bool` |
| `mpsc::channel()` | 스레드 사이의 **우편함**. `tx.send(값)` 으로 넣고 `for msg in rx` 로 꺼낸다 |

Rust 컴파일러는 스레드 사이에서 안전하지 않은 공유를 **컴파일 단계에서 막는다**.
그래서 `Arc`, `Mutex` 같은 도구를 명시적으로 써야 한다.

### 4.13 자식 프로세스: `std::process::Command`

```rust
let mut cmd = Command::new("ssh");
cmd.args(["-o", "ConnectTimeout=10"]);
let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
```

`Stdio::piped()` 는 "자식의 입력/출력을 파이프로 연결해 우리가 읽고 쓰겠다" 는 뜻이다.

---

## 5. Rune 기초

[Rune](https://github.com/anomalyco/rune) 은 Rust 로 데스크톱 GUI 를 만드는 라이브러리다.
GPU 로 직접 그리고, 레이아웃·글꼴·애니메이션을 스스로 처리한다.

### 5.1 핵심 아이디어: 상태 → 화면

```mermaid
flowchart LR
    S[State<br/>프로그램의 모든 데이터] -->|view 함수| E[El 트리<br/>화면 설명]
    E -->|Rune 이 그림| W[창]
    W -->|클릭, 입력| H[핸들러<br/>on_press 등]
    H -->|State 를 고침| S
```

- 화면에 보이는 모든 데이터는 **하나의 `State` 구조체**에 있다.
- `view(&State) -> El` 함수가 "지금 상태라면 화면은 이렇게 생겼다" 를 **매번 처음부터** 만들어 돌려준다.
- 버튼을 누르면 핸들러가 `State` 를 고치고, Rune 이 `view` 를 다시 불러 화면을 갱신한다.
- 화면 요소를 직접 찾아서 고치는 코드(`label.setText(...)`)가 없다. **상태만 고치면 화면은 따라온다.**

웹의 React / Elm 과 같은 방식이다.

### 5.2 화면 요소 만들기: `El` 빌더

모든 화면 요소는 `El` 타입이고, 메서드를 이어 붙여(`.`) 모양을 정한다.

| 함수 | 만드는 것 |
|---|---|
| `col()` | 자식을 **세로로** 쌓는 상자 |
| `row()` | 자식을 **가로로** 늘어놓는 상자 |
| `el()` | 빈 상자 (배경, 점, 버튼 바탕 등) |
| `text("…")` | 글자 |
| `text_input(&edit, 글꼴)` | 입력칸 |

```rust
// 버튼 하나 (src/app/widgets.rs 의 button 함수에서)
el().key(key).role("button").label(label)
    .h(32.0).px(16.0).center().radius(radius::MD).fill(bg)
    .child(text(label).font(type_::TITLE).color(fg))
    .on_press_tx(f)
```

자주 쓰는 메서드:

| 분류 | 메서드 | 뜻 |
|---|---|---|
| 크기 | `w(…)`, `h(…)`, `w_full()`, `h_full()`, `size(w, h)` | 너비·높이 (단위: 포인트) |
| 늘고 줄기 | `grow(1.0)`, `shrink()`, `min_h(0.0)` | 남는 공간을 나눠 갖기 / 모자라면 줄어들기 |
| 간격 | `gap(…)`, `padding(…)`, `px(…)`, `py(…)` | 자식 사이 간격, 안쪽 여백 |
| 정렬 | `center()`, `center_y()`, `items_end()` | 가운데 / 세로 가운데 / 아래쪽 맞춤 |
| 모양 | `fill(색)`, `radius(…)`, `border(두께, 색)`, `opacity(…)` | 배경색, 둥근 모서리, 테두리, 투명도 |
| 글자 | `font(…)`, `color(…)`, `wrap()`, `truncate()`, `selectable(true)` | 글꼴, 색, 줄바꿈, 말줄임, 선택·복사 가능 |
| 자식 | `child(el)`, `children(…)` | 안에 넣기 |
| 스크롤 | `scroll(ScrollSpec::stick_bottom())` | 넘치면 스크롤 (맨 아래를 따라감) |
| 이름 | `key("…")` | 요소의 고유 이름 (테스트 스크립트와 스크롤 대상 지정에 쓴다) |
| 접근성 | `role("button")`, `label("…")` | 화면 낭독기용 정보 |

**레이아웃 규칙 (Flexbox)**: `row()` 안에서 `grow(1.0)` 을 붙인 자식끼리 남는 너비를 나눠 갖는다.
`grow(1.6)` 과 `grow(0.7)` 이면 1.6 : 0.7 비율이다. 접속 상자 줄이 이렇게 되어 있다.

```rust
row().w_full().gap(10.0).items_end()
    .child(col()/* Host */.grow(1.6).shrink())
    .child(field(/* User */).grow(0.7))
    .child(field(/* Password */).grow(0.7))
    .child(/* 체크박스 */)
    .child(connect)                 // grow 가 없으니 내용만큼만 차지
```

결과 칸이 화면의 남는 높이를 다 차지하는 것도 `grow(1.0).shrink().min_h(0.0)` 덕분이다.

### 5.3 색과 글꼴: `tok`

```rust
let t = tok::theme(dark);            // 어두운/밝은 테마의 색 묶음: t.bg, t.card, t.text, t.text_secondary …
let accent = tok::accent(0, dark);   // 강조색 (0 = 파랑, 4 = 초록, 3 = 주황 …)
text("Results").font(type_::TITLE)   // 미리 정한 글꼴 크기/굵기
```

`cx.system_dark()` 가 운영체제의 다크 모드 여부를 알려 준다.

### 5.4 사용자 동작: 핸들러

| 메서드 | 언제 불리나 | 받는 것 |
|---|---|---|
| `on_press(\|s\| …)` | 눌렀을 때 | `&mut State` |
| `on_press_tx(\|s, tx\| …)` | 눌렀을 때 | `&mut State`, `&mut Tx` |
| `on_edit(\|s\| &mut s.command)` | 입력칸에 글자를 쳤을 때 | 고칠 `TextEdit` 을 알려 준다 |
| `on_submit(\|s, tx\| …)` | 입력칸에서 Enter | |
| `on_input_key(\|s, key, tx\| …)` | 입력칸에서 키를 누를 때 (편집기보다 먼저) | `true` 를 돌려주면 키를 가로챈다 |

`Tx` 는 "이번 변경과 함께 해 달라" 는 부탁을 받는 객체다. 이 프로그램에서는

- `tx.scroll_to_bottom("output")`: `key("output")` 인 스크롤 칸을 맨 아래로,
- `tx.open_files(옵션, |s, 결과, tx| …)`: 파일 선택 창을 열고, 고르면 클로저를 부른다.

입력칸의 내용은 `TextEdit` 이 들고 있다. 글자는 `edit.text`, 비우기는 `edit.clear()`, 커서는 `edit.set_caret(위치)`.

### 5.5 다른 스레드에서 상태 고치기: `AppHandle::update`

핸들러는 화면 스레드에서만 불린다. 작업 스레드(ssh 응답을 기다리는 스레드)가 상태를 고치려면
`AppHandle` 로 **"화면 스레드에서 이 클로저를 실행해 줘"** 하고 부탁한다.

```rust
let handle = s.handle.clone();                // AppHandle 은 여러 스레드에 복사해 줄 수 있다
thread::spawn(move || {
    let result = ssh::upload(&target, &files, /* … */);   // 오래 걸리는 일
    handle.update(move |s, _| {               // 화면 스레드에서 실행된다
        // s: &mut State — 여기서 결과를 상태에 넣는다
    });
});
```

`update` 가 끝나면 Rune 이 `view` 를 다시 불러 화면이 바뀐다.

### 5.6 앱 시작: `AppSpec`, `App`

```rust
// src/app.rs 의 run
let app = App::new(AppSpec {
    scenes: &[("demo", scenes::demo), ("hosts", scenes::hosts), ("scripts", scenes::scripts)],
    min_size: Some((820.0, 560.0)),
    ..AppSpec::new("ssh_rune — SSH Runner", (1100.0, 860.0), || unreachable!(…), view::view)
})
.maximized(true)                             // 처음에 최대화
.on_key_capture(actions::interrupt_key);     // 창 어디서든 Ctrl+C
let handle = app.handle();
app.init(move || State::new(handle)).run();  // State 를 만들고 창을 띄운다
```

- `AppSpec::new(제목, 크기, 초기 상태, view 함수)` 가 기본값이고, `..` 앞에 바꿀 항목만 적는다.
- `State` 가 `AppHandle` 을 품어야 해서 `app.init(…)` 으로 상태를 만든다.
- `scenes` 는 미리보기용 상태들이다 (아래 5.8).

### 5.7 rune-kit: 선택 상자 `Select`

`rune-kit` 은 Rune 위에 만든 완성 부품 모음이다. 이 프로그램은 **선택 상자(콤보 박스)** 만 쓴다.

```rust
let mut layer = Vec::new();                       // 위에 떠서 보이는 것들(펼친 목록)을 모으는 곳
let host_select = Select::new("host", &host_options)
    .label("Host")
    .placeholder("Choose a host")
    .appearance(SelectAppearance::Field).fill()
    .current(/* 지금 고른 항목 */)
    .open(s.open == Some("host"))                 // 펼쳐졌는지는 State 가 기억한다
    .on_toggle(|s: &mut State| toggle_open(s, "host"))
    .on_close(|s: &mut State| s.open = None)
    .on_choose(|s: &mut State, v: &str, _: &mut Tx| { /* v: 고른 항목의 글자 */ })
    .build(&k, &mut layer);
// …
rune_kit::root(body, layer)                        // 본문 위에 layer 를 얹는다
```

펼침 여부까지 `State` 에 있다는 점이 5.1 의 원칙 그대로다.

### 5.8 창 없이 확인하기 (헤드리스)

디버그 빌드에는 Rune 의 검사 도구가 들어 있다. 창을 띄우지 않고 화면을 PNG 로 그릴 수 있다.

```sh
target\debug\ssh_rune.exe --snap shot.png --scene demo --size 1280x700
target\debug\ssh_rune.exe --script steps.json --snap after.png --at 2
```

`steps.json` 은 클릭·입력을 흉내 내는 대본이다. `key` 는 코드의 `.key("…")` 이름이다.

```json
{"events": [
  {"t": 0.1, "type": "tap",  "key": "command"},
  {"t": 0.2, "type": "type", "text": "df -h"},
  {"t": 0.6, "type": "key",  "name": "Up"}
]}
```

---

## 6. 전체 흐름

명령 하나를 실행할 때 일어나는 일:

```mermaid
sequenceDiagram
    participant U as 사용자
    participant UI as 화면 스레드<br/>(app)
    participant S as Session<br/>(ssh)
    participant P as ssh.exe
    participant R as 서버의 sh

    U->>UI: 명령 입력 후 Enter
    UI->>UI: run_command → submit
    alt 접속 전
        UI->>S: Session::connect(target)
        S->>P: ssh … host sh 실행
        S->>R: 초기 설정(bootstrap)
        R-->>S: "<표식> READY user@host"
        S-->>UI: Event::Connected
    end
    UI->>S: session.run(id, Job::Command)
    S->>R: 요청 (sh -c '명령' …)
    R-->>S: 출력 줄들
    S-->>UI: Event::Output(id, 줄) …
    R-->>S: "<표식> DONE 0"
    S-->>UI: Event::Done(id, 0)
    UI->>UI: apply → State 수정 → view 다시 그림
```

- 화면 스레드는 **기다리지 않는다**. 기다리는 일은 `ssh` 모듈의 스레드들이 하고, 결과는 `Event` 로 돌아온다.
- 서버에서는 `sh` 하나가 계속 떠 있으면서 요청을 차례로 받는다. 그래서 비밀번호는 접속할 때 한 번만 쓰이고,
  `cd` 가 다음 명령으로 이어진다.

---

## 7. 파일별 해설

### 7.1 `src/config.rs`: 설정 읽기

```rust
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    pub name: String,
    pub host: String,
    pub port: Option<u16>,        // 없어도 되는 값은 Option
    pub user: Option<String>,
    pub identity: Option<String>,
    #[serde(default)]             // 없으면 빈 문자열
    pub description: String,
}
```

TOML 의 `[[hosts]]` 한 항목이 `Host` 하나가 된다. 변환 코드는 `serde` 가 `derive` 로 자동으로 만든다.

| 함수 | 하는 일 |
|---|---|
| `find()` | 설정 파일 위치 찾기 (2.3 의 순서) |
| `load(path)` | 읽고 변환한 뒤, 이름이 비었거나 겹치는지 검사 |
| `scripts_dir(path)` | 설정 파일 옆의 `scripts` 폴더 경로 |
| `Config::host(name)`, `Config::script(label)` | 이름으로 찾기 |
| `Config::user_for(host)` | 호스트의 user, 없으면 `defaults.user` |

### 7.2 `src/ssh.rs`, `src/ssh/`: SSH 와 주고받기

`ssh.rs` 는 세션(접속, 작업 차례, 출력 나누기)을, 하위 모듈은 원격 셸 코드(`remote`), ssh/scp 명령(`command`),
새 터미널(`terminal`), 업로드(`upload`)를 맡는다.

#### 접속 정보와 작업

```rust
pub enum Auth { KeyOnly, Password(String) }      // 키 인증만 / 비밀번호로 답하기

pub struct Target {                              // 어디에, 어떻게 접속할지
    pub host: String, pub port: Option<u16>, pub user: String,
    pub identity: Option<String>, pub timeout: u64,
    pub auth: Auth, pub accept_new_host_key: bool,
}

pub enum Job {                                   // 서버에서 할 일
    Command(String),
    Script { name: String, body: String },
}

pub enum Event {                                 // 세션이 화면에 알리는 일
    Connected(String), Output(u64, String), Done(u64, i32), Cancelled(u64), Ssh(String), Closed(Option<String>),
}
```

#### ssh 명령 만들기 (`ssh/command.rs`): `base_command`, `build_ssh_command`

`ssh` 와 `scp` 에 공통인 옵션(연결 제한 시간, 호스트 키, 인증 방식, 포트, 키 파일)을 `base_command` 가 붙인다.

- 비밀번호가 없으면 `-o BatchMode=yes`: 묻지 않고 키 / ssh-agent 인증만 한다. 새 터미널 창(`interactive`)에서는
  켜지 않는다: 키 인증이 안 되면 ssh 가 창에서 비밀번호를 묻는다.
- 비밀번호가 있으면 **`SSH_ASKPASS`** 를 쓴다. ssh 는 비밀번호가 필요할 때 이 환경 변수에 적힌 프로그램을
  실행해서 답을 받는다. 그 프로그램이 **이 실행 파일 자신**이다. `main` 첫 줄의 `ssh::serve_askpass()` 가
  "ssh 가 나를 비밀번호 질문용으로 띄웠으면 답만 하고 끝낸다" 를 처리한다.
- `hide_console`: Windows 에서 ssh 콘솔 창이 깜빡 뜨지 않게 한다.

#### 세션: `Session::start`

ssh 를 실행하고 **스레드 세 개**를 띄운다.

```mermaid
flowchart LR
    subgraph ssh.exe
      O[stdout]
      E[stderr]
      I[stdin]
    end
    O --> T1[스레드1<br/>줄 단위로 읽기] -->|Msg::Line| Q[(채널)]
    UI[화면: session.run] -->|Msg::Job| Q
    Q --> T3[스레드3: drive<br/>요청 보내고 출력 나누기] --> I
    T3 -->|Event| CB[emit → 화면]
    E --> T2[스레드2<br/>ssh 메시지] -->|Event::Ssh| CB
```

`drive` 함수는 채널에서 메시지를 하나씩 꺼내 처리하는 **상태 기계**다.

- 접속 전: `READY` 표식 줄을 기다린다. 오면 `Event::Connected`.
- 작업이 들어오면 큐에 넣고, 실행 중인 작업이 없으면 하나 꺼내 서버로 보낸다.
- 출력 줄이 오면 `Event::Output`, `DONE` 표식 줄이 오면 `Event::Done` 을 알리고 서버에 `END` 줄을 보낸다.
- `Msg::Interrupt`(`Session::interrupt`, Ctrl+C)가 오면 큐의 작업을 버리며 `Event::Cancelled` 를 알리고,
  실행 중인 작업이 있으면 서버에 `INT` 줄을 보낸다.
- ssh 가 끝나 stdout 이 닫히면(`Msg::Eof`) 끝난다. 그 뒤 `Event::Closed`.

#### 서버와의 약속 (원격 규약, `ssh/remote.rs`)

서버의 `sh` 는 표준 입력으로 셸 명령을 읽어 실행한다. 우리는 다음을 보낸다.

1. **처음 한 번** (`bootstrap`): 표식 문자열을 변수에 넣고, 준비됐다는 줄을 출력하게 한다.
   ```sh
   __M='SSHRUNE_3f9a…'           # 세션마다 새로 만든 무작위 표식
   # …
   printf '%s READY %s@%s\n' "$__M" "$(id -un)" "$(hostname)"
   ```
2. **작업마다** (`job_request`): 감시자를 띄우고, 자식 셸에서 실행하고, 끝나면 종료 코드를 표식과 함께 출력하게 한다.
   ```sh
   cd "$__cwd"; __watch "$__pty" & __w=$!; sh -c '<명령>' ssh_rune </dev/null 3<&- 2>&1; __r=$?; …; printf '\n%s DONE %s\n' "$__M" "$__r"; wait $__w
   ```
   - `</dev/null`: 명령이 입력을 기다리며 멈추지 않게 한다.
   - `2>&1`: 오류 출력도 결과에 함께 보인다.
   - 명령이 끝난 디렉터리를 파일에 남겨 두었다가 다음 작업을 거기서 시작한다 (`cd` 가 이어지는 이유).
   - 스크립트는 첫 줄 `#!` 의 인터프리터로 실행한다 (없으면 `sh`).
   - **감시자** `__watch` (`bootstrap` 이 정의): 작업이 도는 동안 서버 `sh` 의 표준 입력(fd 3 으로 복제해 둠)에서
     한 줄씩 읽는다. `INT` 면 Ctrl+C 를 보낸다 — 가짜 터미널이면 `script` 의 입력 FIFO 에 `\003` 을 써서
     터미널이 전경 작업에 SIGINT 를 보내게 하고, 아니면 서버 `sh` 의 자손 프로세스(`ps -ef` 로 찾음)에 SIGINT 를 보낸다.
     `END` 면 끝나고, 서버 `sh` 는 그제야(`wait $__w`) 다음 요청을 읽는다. 그래서 둘이 같은 줄을 읽지 않는다.
   - SIGINT 를 무시하는 프로그램은 멈추지 않는다. 그때는 `Stop (disconnect)` 로 접속을 끊는다.
3. **명령은 가짜 터미널에서** (서버가 Linux 이고 `script`, `bash` 가 있을 때, `bootstrap` 이 확인):
   ```sh
   TERM=xterm-256color script -qec "exec bash -ic '<명령>'" /dev/null <>"$__FIFO"
   ```
   - `script` 가 터미널을 만들고, `bash -i` 가 `.bashrc` 를 읽는다. 그래서 MobaXterm 처럼 alias 와
     `ls --color=auto`, `grep --color=auto` 의 색이 나온다. 파이프(`ls | grep …`) 중간은 터미널이 아니라 색이 없다.
   - 터미널 폭은 200 칸, `less` 같은 페이저는 쓰지 않는다 (`PAGER=cat`). bash 기록 파일은 남기지 않는다.
   - `script` 의 입력은 읽기·쓰기로 연 FIFO 다 (데이터도 EOF 도 오지 않음). CentOS 7 의 `script`(util-linux 2.23)는
     입력이 EOF 면 명령을 기다리지 않고 바로 끝나서, 출력이 결과에 담기지 못한다 (`(no output)`).
     명령 자신의 입력은 터미널 안에서 `/dev/null` 로 돌려 `cat` 같은 명령이 기다리지 않는다.
   - 조건이 안 되면 위 2 처럼 터미널 없이 실행한다 (색 없음). 스크립트는 언제나 터미널 없이 실행한다.

화면은 출력의 ANSI 색 코드(`ESC[01;34m` 등)를 `ansi.rs` 에서 글자와 색 구간으로 나눠 그린다.
색 이외의 제어 문자는 지우고, 복사하면 글자만 복사된다.

표식이 무작위라서 명령 출력이 우연히 표식과 같아질 일은 없다.

#### 업로드 (`ssh/upload.rs`): `upload`

`scp` 를 따로 실행한다 (`scp -o … ./파일 user@host:` — 끝의 `:` 뒤가 비어 있으면 홈 디렉터리).
파일이 있는 폴더에서 `./이름` 으로 넘기는 이유는 `C:\…` 의 `:` 를 scp 가 원격 주소로 착각하지 않게 하려는 것이다.

#### 새 터미널 (`ssh/terminal.rs`): `open_terminal`

`Open in terminal` 은 이 프로그램의 세션을 쓰지 않고 새 콘솔 창에서 `ssh -t … host '<원격 명령>'` 을 실행한다.
창은 Windows 의 기본 터미널 앱(Windows Terminal 또는 콘솔)으로 열린다. 명령이 끝나도 **접속은 그대로** 남아
그 창에서 이어서 명령을 입력할 수 있다.

- 띄우기 (`spawn_in_console`): `cmd /d /v:off /c start "제목" "ssh" "인자" …`. ssh 를 직접 새 콘솔로 띄우면 이 프로그램에
  표준 입출력이 있을 때(터미널에서 실행, 디버그 빌드) 새 창이 그것을 물려받아 키 입력을 받지 못한다. 인자는 모두
  큰따옴표로 감싸 cmd 가 `&`, `|` 등을 해석하지 않게 한다 (`win_quote`, 큰따옴표가 든 값은 거부).
- 원격 명령 (`terminal_request`): 셸 시작 파일 `TERMINAL_RC` 에 명령을 넣어 **base64** 로 실어 보낸다. 그래서
  Windows 명령줄·cmd·원격 로그인 셸의 따옴표 규칙을 신경 쓰지 않아도 된다. 원격에서 풀어 임시 파일에 쓰고
  `bash --rcfile <파일> -i` 로 **대화형 bash 하나**를 띄운다. 그 bash 는
  1. 로그인 셸처럼 `/etc/profile`, `~/.bash_profile`(보통 그 안에서 `~/.bashrc`)을 읽고,
  2. 프롬프트와 명령을 화면에 보인 뒤 명령을 실행하고,
  3. 그대로 프롬프트를 띄운다. 명령은 첫 프롬프트 때 기록에 넣어 ↑ 로 다시 부를 수 있다.

  그래서 alias 와 색이 그대로고, 명령 안의 `cd` 가 이어지고, Ctrl+C 는 명령만 멈춘다.
  bash 가 없는 서버에서는 `sh` 로 명령을 실행한 뒤 로그인 셸로 바뀐다.
- 명령을 별도의 `bash -ic` 로 실행하고 셸을 새로 띄우면 안 된다: 명령이 하나뿐이면 그 bash 가 명령을 exec 하면서
  터미널의 전경 프로세스 그룹을 되돌리지 않아, 새로 띄운 셸이 터미널을 얻지 못하고 멈춘다.

#### 테스트

각 파일 끝의 `#[cfg(test)] mod tests` 는 `cargo test` 때만 컴파일된다. SSH 서버 없이 확인하려고
**로컬 `sh` 를 원격 셸 대신** 띄워 같은 규약으로 명령을 보내고 결과를 검사한다
(`cd` 유지, 종료 코드, 줄바꿈 없는 출력, 스크립트, 연달아 맡긴 작업의 순서, Ctrl+C 중단과 대기 작업 취소,
새 터미널의 원격 명령이 특수 문자를 그대로 실행하는지 등).

### 7.3 `src/app.rs`, `src/app/`: 화면과 동작

| 파일 | 내용 |
|---|---|
| `app.rs` | `State`, `Entry`, `Status` 등 상태와 상태를 바꾸는 메서드 (`State::connect`, `submit`, `apply` …), `event_sink`, 창을 띄우는 `run` |
| `app/actions.rs` | 버튼·키·입력칸 핸들러 (`run_command`, `open_terminal`, `interrupt_key` …) |
| `app/view.rs` | `view` 와 결과 항목 `entry_view`, 등록 명령 목록 `commands_panel` |
| `app/widgets.rs` | `card`, `caption`, `field`, `checkbox`, `button`, `input_height`, 색 `red`, 고정폭 글꼴 `MONO` |
| `app/scenes.rs` | 헤드리스 미리보기 장면 `demo`, `hosts`, `scripts` |

#### 상태 `State`

| 필드 | 뜻 |
|---|---|
| `config`, `config_path` | 읽은 설정 (실패하면 `Err(오류문)`) |
| `host` | 고른 호스트 이름 |
| `open` | 펼쳐진 선택 상자 (`"host"` / `"script"` / 없음) |
| `user`, `password`, `command` | 입력칸 내용 (`TextEdit`) |
| `history`, `history_pos`, `history_draft` | 명령 기록과 ↑↓ 로 불러오는 위치 |
| `conn`, `session` | 접속 상태와 실행 중인 세션 |
| `generation` | 세션 번호. 끊은 세션이 늦게 보낸 이벤트를 무시하는 데 쓴다 |
| `entries`, `next_id` | 결과 목록과 다음 번호 |
| `active` | 세션에 맡긴 작업 중 안 끝난 것 (맨 앞이 실행 중, 나머지는 대기) |
| `notice` | 결과 제목 옆에 보일 오류 한 줄 |
| `log` | 접속 로그 |
| `handle` | 다른 스레드에서 상태를 고칠 때 쓰는 `AppHandle` |

#### 주요 동작 함수 (`app.rs` 의 `State` 메서드, `app/actions.rs` 의 핸들러)

| 함수 | 언제 | 하는 일 |
|---|---|---|
| `State::reload_config` | 시작할 때, `Reload config` | 설정을 다시 읽는다 |
| `State::select_host` | 호스트를 고를 때 | 접속을 끊고, 계정 칸을 그 호스트의 user 로 |
| `State::target` | 접속/업로드 전 | 입력칸 값으로 `Target` 을 만든다 |
| `State::connect` / `disconnect` | `Connect` 버튼, 자동 접속 | 세션을 만들거나 버린다 (버리면 ssh 가 끝난다) |
| `State::interrupt` | Ctrl+C, `Interrupt (Ctrl+C)` | 실행 중인 작업을 중단하고 대기 중인 작업을 취소한다 (접속은 그대로) |
| `interrupt_key` | 창 어디서든 Ctrl+C (`App::on_key_capture`) | 작업이 실행 중이고 고른 글자가 없으면 `State::interrupt`. 고른 글자가 있으면 복사에 양보 |
| `State::submit` | 명령/스크립트 실행 | 결과 항목을 추가하고 세션에 작업을 맡긴다 |
| `State::apply` | 세션 이벤트가 올 때 | `Event` 에 따라 상태를 고친다 |
| `event_sink` | 접속할 때 | 세션 → 화면 다리. 쌓인 이벤트를 한 번에 적용해 출력이 많아도 느려지지 않게 한다 |
| `run_command` | Enter, `Run` | `take_command` 로 꺼내 기록에 넣고 `submit` |
| `open_terminal` | `Open in terminal` | `ssh::open_terminal` 로 새 터미널 창을 연다. 입력이 비어 있으면 셸만 |
| `command_history_key` | 명령 칸에서 ↑↓ | 기록에서 꺼내 입력칸에 넣는다 |
| `run_script` | 스크립트를 고를 때 | `scripts/파일` 을 읽어 `submit` |
| `pick_upload` → `upload` | `Upload file…` | 파일 선택 창 → 스레드에서 `ssh::upload` |

`command_history_key` 를 예로 보자.

```rust
fn command_history_key(s: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.mods != Mods::default() || s.history.is_empty() {
        return false;                                   // Ctrl 등이 눌렸거나 기록이 없으면 편집기에 맡긴다
    }
    let next = match (&ev.key, s.history_pos) {
        (Key::Up, None) => {                            // 처음 ↑: 입력 중이던 내용을 보관하고 맨 마지막 기록으로
            s.history_draft = s.command.text.clone();
            Some(s.history.len() - 1)
        }
        (Key::Up, Some(i)) => Some(i.saturating_sub(1)),            // 더 오래된 것으로 (0 아래로는 안 감)
        (Key::Down, Some(i)) if i + 1 < s.history.len() => Some(i + 1),
        (Key::Down, Some(_)) => None,                   // 맨 아래를 지나면 보관했던 내용으로
        _ => return false,
    };
    // … 입력칸 글자를 바꾸고 커서를 끝으로
    true                                                // 키를 가로챘다
}
```

#### 화면 (`app/view.rs`, `app/widgets.rs`)

`view` 는 위에서 아래로 머리글 → 접속 상자 → 실행 상자 → 결과 제목 → 결과 칸 → 접속 로그를 만들어
`col()` 에 차례로 넣는다. 반복되는 모양은 `widgets.rs` 의 작은 함수로 뺐다.

| 함수 | 만드는 것 |
|---|---|
| `card(t)` | 둥근 테두리 상자 |
| `caption(t, 글)` | 작은 회색 이름표 |
| `field(…)` | 이름표 + 한 줄 입력칸 |
| `button(…)` | 버튼 (누를 수 없으면 흐리게, 핸들러 없음) |
| `checkbox(…)` | 체크박스 |
| `input_height(select)` | 선택 상자를 입력칸 높이에 맞춤 |
| `entry_view(…)` | 결과 항목 하나 (제목, 상태 배지, 출력) |

#### 시작점 `main` (`main.rs`)

```rust
fn main() {
    if ssh::serve_askpass() {   // ssh 가 비밀번호를 물으려고 나를 띄운 경우: 답하고 끝
        return;
    }
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    app::run();                 // 창을 띄운다 (src/app.rs)
}
```

---

## 8. 따라 해 보기

### 8.1 스크립트 추가 (코드 수정 없음)

1. `scripts/memory.sh` 를 만든다.
   ```sh
   #!/bin/sh
   free -h
   ```
2. `ssh_rune.toml` 에 항목을 추가한다.
   ```toml
   [[scripts]]
   label = "Memory"
   file = "memory.sh"
   description = "free -h"
   ```
3. 프로그램에서 `Reload config` 를 누르면 목록에 나타난다.

### 8.2 호스트 추가 (코드 수정 없음)

```toml
[[hosts]]
name = "web-01"
host = "203.0.113.10"
port = 2222
user = "deploy"
identity = "~/.ssh/web01_ed25519"
description = "web server"
```

### 8.2.1 자주 쓰는 명령 추가 (코드 수정 없음)

```toml
[[commands]]
title = "Kernel messages"
command = "dmesg | tail -n 30"
```

`Reload config` 를 누르면 결과 오른쪽 `Commands` 목록에 제목이 나타난다. 제목을 누르면 명령이
입력칸에 채워지고, `Run` (또는 Enter) 으로 실행한다. 제목에 마우스를 올리면 명령이 보인다.

### 8.3 버튼 추가: 접속 로그 지우기

결과 제목 줄의 `Clear` 버튼 옆에 `Clear log` 버튼을 넣어 보자.

1. `src/app/view.rs` 의 `view` 함수에서 이 줄을 찾는다.
   ```rust
   let output_head = output_head.child(button(&t, accent, "clear", "Clear", false, !s.entries.is_empty(), |s, _| s.entries.clear()));
   ```
2. 그 줄을 아래로 바꾼다. 기존 `button` 함수를 그대로 쓴다.
   ```rust
   let clear_log = button(&t, accent, "clear-log", "Clear log", false, !s.log.is_empty(), |s, _| s.log.clear());
   let output_head = output_head
       .child(clear_log)
       .child(button(&t, accent, "clear", "Clear", false, !s.entries.is_empty(), |s, _| s.entries.clear()));
   ```
   - `|s, _| s.log.clear()` 가 누를 때 할 일이다. 상태(`s.log`)만 비우면 화면은 알아서 바뀐다.
   - `!s.log.is_empty()`: 로그가 있을 때만 누를 수 있게.
   - 순서가 중요하다: `clear_log` 를 `output_head` 에 넣기 전에 만들어야 한다.
3. `cargo run` 으로 확인한다.

### 8.4 상태 배지 문구 바꾸기

`src/app/view.rs` 의 `entry_view` 에서 `match e.status { … }` 의 글자만 바꾸면 된다. 새 상태를 추가하고 싶으면
`src/app.rs` 의 `enum Status` 에 변형을 추가한다. 그러면 처리하지 않은 `match` 를 컴파일러가 모두 알려 주니,
알려 준 곳을 하나씩 채우면 된다.

---

## 9. 확인과 문제 해결

| 하고 싶은 것 | 명령 |
|---|---|
| 컴파일만 확인 (빠름) | `cargo check` |
| 빌드 | `cargo build` |
| 테스트 | `cargo test` (로컬에 `sh` 가 있어야 함. Git for Windows / MSYS2 의 `sh`) |
| 화면을 PNG 로 | `target\debug\ssh_rune.exe --snap shot.png --scene demo` |
| 다른 설정 파일로 | `set SSH_RUNE_CONFIG=C:\path\other.toml` 후 실행 |

자주 보는 컴파일 오류:

| 오류 | 흔한 원인과 해결 |
|---|---|
| `mismatched types: expected String, found &str` | `"글자".to_string()` 또는 `.into()` 를 붙인다 |
| `cannot borrow … as mutable because it is also borrowed as immutable` | 읽은 값을 먼저 변수에 꺼내 두고(`clone`), 그다음 고친다 (4.7) |
| `non-exhaustive patterns` | `match` 에서 빠진 경우를 추가한다 (4.5) |
| `use of moved value` | 넘겨준 값을 또 썼다. 넘기기 전에 `.clone()` 하거나 `&` 로 빌려준다 |
| `cannot be sent between threads safely` | 스레드에 넘기는 값은 `Send` 여야 한다. `Rc` 대신 `Arc`, `RefCell` 대신 `Mutex` |

실행 중 문제:

| 증상 | 확인할 것 |
|---|---|
| `config file ssh_rune.toml not found` | 실행 위치, 또는 `SSH_RUNE_CONFIG` |
| `Host key verification failed` | 처음 접속하는 서버면 `Accept new host key` 를 켠다 |
| `Permission denied` | 계정/비밀번호/키 파일 |
| 결과가 계속 `Running…` | 끝나지 않는 명령(`tail -f`, `top` 등). Ctrl+C(`Interrupt`)로 멈추고, 그래도 안 멈추면 `Stop (disconnect)`. 화면 입력이 필요한 명령은 쓸 수 없다 |

---

## 10. 용어집

| 용어 | 뜻 |
|---|---|
| crate | Rust 라이브러리/프로그램 단위 |
| cargo | Rust 의 빌드 도구이자 패키지 관리자 |
| 빌림 (borrow) | 값을 넘기지 않고 `&` / `&mut` 로 잠시 쓰게 하는 것 |
| 클로저 | `\|인자\| 본문` 형태의 이름 없는 함수 |
| `El` | Rune 의 화면 요소 하나 |
| `view` | 상태를 받아 화면(`El` 트리)을 만드는 함수 |
| 핸들러 | 클릭·입력 때 불리는 함수 (`on_press` 등) |
| `Tx` | 핸들러가 "스크롤해 줘, 파일 창 열어 줘" 같은 부탁을 넣는 곳 |
| `AppHandle` | 다른 스레드에서 상태를 고치게 해 주는 손잡이 |
| 헤드리스 | 창 없이 화면을 그려 검사하는 방식 |
| SSH_ASKPASS | ssh 가 비밀번호를 물을 때 실행하는 프로그램을 지정하는 환경 변수 |
| 파이프 | 프로세스의 입출력을 다른 프로세스와 잇는 통로 |
