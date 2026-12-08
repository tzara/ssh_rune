//! 화면 앱의 바탕: 상태 `State`, 결과 항목 `Entry`, 세션 이벤트 적용, 앱 시작 `run`.
//!
//! 나머지는 하위 모듈에 있다 (하위 모듈은 이 모듈의 비공개 항목을 그대로 쓴다).
//! - `actions`: 사용자 동작 (버튼, 키, 입력칸 핸들러)
//! - `view`: 화면 만들기 (상태 → 요소 트리)
//! - `widgets`: 여러 곳에서 쓰는 화면 조각 (버튼, 입력칸, 카드 …)
//! - `scenes`: 헤드리스 미리보기 장면 (`--scene`)

mod actions;
mod scenes;
mod view;
mod widgets;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rune::{App, AppHandle, AppSpec, ColorScheme, TextEdit, Tx};

use crate::ansi;
use crate::config::{self, Config};
use crate::ssh::{self, Auth, Event, Job, Session, Target};

/// 작업 하나의 출력을 이만큼만 보관한다 (넘으면 이후는 버린다)
const MAX_OUTPUT: usize = 512 * 1024;
const MAX_LOG: usize = 200;
/// 기억하는 명령 수 (위/아래 화살표로 불러온다)
const MAX_HISTORY: usize = 200;

/// 창을 띄운다. 처음 열 때 화면을 꽉 채운다 (최대화). 복원하면 아래 크기로 돌아간다.
pub fn run() {
    let app = App::new(AppSpec {
        scenes: &[("demo", scenes::demo), ("hosts", scenes::hosts), ("scripts", scenes::scripts)],
        min_size: Some((820.0, 560.0)),
        ..AppSpec::new("ssh_rune — SSH Runner", (1100.0, 860.0), || unreachable!("App::init supplies the state"), view::view)
    })
    .maximized(true)
    .on_key_capture(actions::interrupt_key);
    let handle = app.handle();
    app.init(move || State::new(handle)).run();
}

enum Conn {
    Off,
    Connecting,
    /// 원격의 "사용자@호스트명"
    On(String),
}

enum Status {
    Running,
    Exit(i32),
    /// 끝나기 전에 접속이 끊김
    Aborted,
    /// 시작하기 전에 Ctrl+C 로 취소됨
    Cancelled,
    /// 시작하지 못함 (출력에 이유)
    Failed,
}

#[derive(Clone, Copy)]
enum Kind {
    Command,
    Script,
    Upload,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Command => "Command",
            Kind::Script => "Script",
            Kind::Upload => "Upload",
        }
    }
}

struct Entry {
    id: u64,
    kind: Kind,
    title: String,
    /// 제어 문자를 뺀 출력 글자
    output: String,
    /// 출력의 색·굵게 구간 (ANSI SGR)
    runs: Vec<ansi::Run>,
    /// 다음 줄로 이어지는 글자 모양
    style: ansi::Style,
    truncated: bool,
    status: Status,
    /// Ctrl+C 로 중단을 요청했음
    interrupted: bool,
}

impl Entry {
    fn new(id: u64, kind: Kind, title: String) -> Self {
        Entry { id, kind, title, output: String::new(), runs: Vec::new(), style: ansi::Style::default(), truncated: false, status: Status::Running, interrupted: false }
    }

    fn append(&mut self, line: &str) {
        if self.truncated {
            return;
        }
        if self.output.len() + line.len() + 1 > MAX_OUTPUT {
            self.truncated = true;
            return;
        }
        if !self.output.is_empty() {
            self.output.push('\n');
        }
        ansi::push_line(line, &mut self.style, &mut self.output, &mut self.runs);
    }
}

struct State {
    config_path: Option<PathBuf>,
    config: Result<Config, String>,
    /// 고른 호스트 이름
    host: Option<String>,
    /// 열려 있는 선택 상자 ("host" | "script")
    open: Option<&'static str>,
    user: TextEdit,
    password: TextEdit,
    accept_new_host_key: bool,
    command: TextEdit,
    /// 실행한 명령 (오래된 것부터)
    history: Vec<String>,
    /// 화살표로 불러온 history 위치. None 이면 불러오는 중이 아님.
    history_pos: Option<usize>,
    /// 불러오기 전에 입력하던 내용 (맨 아래로 내려오면 되돌린다)
    history_draft: String,
    conn: Conn,
    session: Option<Session>,
    /// 세션마다 올린다. 이전 세션이 늦게 보낸 이벤트는 버린다.
    generation: u64,
    entries: Vec<Entry>,
    next_id: u64,
    /// 세션에 맡겨 아직 끝나지 않은 작업 id (맡긴 순서). 맨 앞이 실행 중, 나머지는 대기 중.
    active: Vec<u64>,
    /// 화면에 띄울 오류 한 줄
    notice: Option<String>,
    /// 접속 / ssh 메시지
    log: Vec<String>,
    /// 색 테마 (설정의 ui.theme 로 시작, 머리글 버튼으로 바꾼다)
    theme: config::Theme,
    handle: AppHandle<State>,
}

impl State {
    fn new(handle: AppHandle<State>) -> Self {
        let mut s = State {
            config_path: None,
            config: Err(String::new()),
            host: None,
            open: None,
            user: TextEdit::new(""),
            password: TextEdit::new("").secure(),
            accept_new_host_key: false,
            command: TextEdit::new(""),
            history: Vec::new(),
            history_pos: None,
            history_draft: String::new(),
            conn: Conn::Off,
            session: None,
            generation: 0,
            entries: Vec::new(),
            next_id: 1,
            active: Vec::new(),
            notice: None,
            log: Vec::new(),
            theme: config::Theme::System,
            handle,
        };
        s.reload_config();
        s
    }

    /// 설정 파일을 (다시) 읽는다. 고른 호스트가 그대로 있으면 유지하고, 없으면 첫 호스트를 고른다.
    /// 테마는 설정의 ui.theme 로 되돌린다 (설정을 읽지 못하면 그대로 둔다).
    fn reload_config(&mut self) {
        match config::find() {
            Ok(path) => {
                self.config = config::load(&path);
                self.config_path = Some(path);
            }
            Err(e) => {
                self.config = Err(e);
                self.config_path = None;
            }
        }
        if let Ok(c) = &self.config {
            self.set_theme(c.ui.theme);
        }
        let cfg = self.config.as_ref().ok();
        let kept = self.host.as_deref().is_some_and(|h| cfg.is_some_and(|c| c.host(h).is_some()));
        if !kept {
            let first = cfg.and_then(|c| c.hosts.first()).map(|h| h.name.clone());
            self.select_host(first);
        }
    }

    /// 화면 색과 창 제목 표시줄을 함께 바꾼다.
    fn set_theme(&mut self, theme: config::Theme) {
        self.theme = theme;
        self.handle.set_color_scheme(match theme {
            config::Theme::System => ColorScheme::System,
            config::Theme::Light => ColorScheme::Light,
            config::Theme::Dark => ColorScheme::Dark,
        });
    }

    fn select_host(&mut self, name: Option<String>) {
        if self.host == name {
            return;
        }
        self.disconnect("Disconnected because the host changed");
        let cfg = self.config.as_ref().ok();
        let user = name.as_deref().and_then(|n| cfg.and_then(|c| Some(c.user_for(c.host(n)?))));
        self.user = TextEdit::new(user.unwrap_or_default());
        self.host = name;
    }

    fn push_log(&mut self, line: String) {
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
        }
        self.log.push(line);
    }

    /// 세션에 맡긴 작업 중 끝나지 않은 것을 중단으로 표시한다 (세션이 끝났을 때).
    /// 업로드는 세션과 따로 돌므로 건드리지 않는다.
    fn abort_running(&mut self) {
        let active = std::mem::take(&mut self.active);
        for e in &mut self.entries {
            if active.contains(&e.id) {
                e.status = Status::Aborted;
            }
        }
    }

    /// 지금 입력칸의 호스트/계정/비밀번호로 만든 접속 대상과 표시용 주소.
    fn target(&self) -> Result<(Target, String), String> {
        let cfg = self.config.as_ref().map_err(Clone::clone)?;
        let host = self.host.as_deref().and_then(|n| cfg.host(n)).ok_or("Choose a host")?;
        let user = self.user.text.trim().to_string();
        let password = &self.password.text;
        let target = Target {
            host: host.host.clone(),
            port: host.port,
            user: user.clone(),
            identity: cfg.identity_for(host),
            timeout: cfg.timeout(),
            auth: if password.is_empty() { Auth::KeyOnly } else { Auth::Password(password.clone()) },
            accept_new_host_key: self.accept_new_host_key,
        };
        Ok((target, host.address(&user)))
    }

    fn push_entry(&mut self, kind: Kind, title: String) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(Entry::new(id, kind, title));
        id
    }

    fn entry_mut(&mut self, id: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().rev().find(|e| e.id == id)
    }

    fn connect(&mut self) -> Result<(), String> {
        let (target, addr) = self.target()?;
        self.generation += 1;
        self.session = Some(Session::connect(&target, event_sink(self.handle.clone(), self.generation))?);
        self.conn = Conn::Connecting;
        self.push_log(format!("[*] Connecting to {addr}…"));
        Ok(())
    }

    fn disconnect(&mut self, why: &str) {
        if self.session.take().is_some() {
            // Session 을 버리면 ssh 가 끝난다. 그 세션의 남은 이벤트는 버린다.
            self.generation += 1;
            self.conn = Conn::Off;
            self.abort_running();
            self.push_log(format!("[*] {why}"));
        }
    }

    /// Ctrl+C: 실행 중인 작업을 중단하고 대기 중인 작업은 취소한다 (터미널에서처럼). 접속은 그대로다.
    fn interrupt(&mut self) {
        let (Some(session), Some(&id)) = (&self.session, self.active.first()) else { return };
        session.interrupt();
        if let Some(e) = self.entry_mut(id) {
            e.interrupted = true;
        }
    }

    /// 작업을 맡긴다. 접속돼 있지 않으면 먼저 접속한다 (작업은 접속 뒤 실행된다).
    /// 앞의 작업이 아직 실행 중이면 그 뒤에 차례로 실행된다.
    fn submit(&mut self, kind: Kind, title: String, job: Job, tx: &mut Tx) {
        self.notice = None;
        if self.session.is_none() {
            if let Err(e) = self.connect() {
                self.notice = Some(e);
                return;
            }
        }
        let id = self.push_entry(kind, title);
        self.active.push(id);
        // 세션이 이미 끝났다면 곧 Closed 가 와서 이 작업을 중단으로 표시한다
        self.session.as_ref().expect("connected above").run(id, job);
        tx.scroll_to_bottom("output");
    }

    fn apply(&mut self, generation: u64, ev: Event) {
        if generation != self.generation {
            return;
        }
        match ev {
            Event::Connected(who) => {
                self.push_log(format!("[*] Connected: {who}"));
                self.conn = Conn::On(who);
            }
            Event::Output(id, line) => {
                if let Some(e) = self.entries.iter_mut().rev().find(|e| e.id == id) {
                    e.append(&line);
                }
            }
            Event::Done(id, code) => {
                self.active.retain(|&a| a != id);
                if let Some(e) = self.entries.iter_mut().rev().find(|e| e.id == id) {
                    e.status = Status::Exit(code);
                }
            }
            Event::Cancelled(id) => {
                self.active.retain(|&a| a != id);
                if let Some(e) = self.entry_mut(id) {
                    e.status = Status::Cancelled;
                }
            }
            Event::Ssh(line) => self.push_log(format!("[ssh] {line}")),
            Event::Closed(error) => {
                self.session = None;
                self.conn = Conn::Off;
                self.abort_running();
                match error {
                    Some(e) => {
                        self.notice = e.lines().next().map(str::to_string);
                        for line in e.lines() {
                            self.push_log(format!("[!] {line}"));
                        }
                    }
                    None => self.push_log("[*] Connection closed".into()),
                }
            }
        }
    }
}

/// 세션 이벤트를 UI 스레드로 넘긴다. 쌓인 이벤트는 한 번의 update 에서 함께 적용한다
/// (출력이 많아도 줄마다 화면을 다시 만들지 않는다).
fn event_sink(handle: AppHandle<State>, generation: u64) -> ssh::Emit {
    let pending: Arc<Mutex<Vec<Event>>> = Arc::default();
    Arc::new(move |ev| {
        let first = {
            let mut q = pending.lock().unwrap();
            q.push(ev);
            q.len() == 1
        };
        if first {
            let pending = pending.clone();
            handle.update(move |s, _| {
                let events = std::mem::take(&mut *pending.lock().unwrap());
                for ev in events {
                    s.apply(generation, ev);
                }
            });
        }
    })
}
