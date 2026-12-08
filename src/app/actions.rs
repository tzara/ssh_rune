//! 사용자 동작: 버튼·키·입력칸 핸들러. 화면(`view`)이 이 함수들을 이벤트에 단다.

use std::path::PathBuf;
use std::thread;

use rune::{FileDialogOptions, Key, KeyEvent, Mods, Tx};

use super::{Kind, MAX_HISTORY, State, Status};
use crate::config;
use crate::ssh::{self, Job};

/// 머리글의 테마 버튼: 누를 때마다 System → Dark → Light 순으로 바꾼다 (설정 파일은 그대로).
pub(super) fn cycle_theme(s: &mut State, _: &mut Tx) {
    s.set_theme(match s.theme {
        config::Theme::System => config::Theme::Dark,
        config::Theme::Dark => config::Theme::Light,
        config::Theme::Light => config::Theme::System,
    });
}

pub(super) fn toggle_open(s: &mut State, key: &'static str) {
    s.open = if s.open == Some(key) { None } else { Some(key) };
}

pub(super) fn toggle_connection(s: &mut State, _: &mut Tx) {
    if s.session.is_some() {
        s.disconnect("Disconnected");
    } else {
        s.notice = None;
        if let Err(e) = s.connect() {
            s.notice = Some(e);
        }
    }
}

pub(super) fn connect_on_enter(s: &mut State, tx: &mut Tx) {
    if s.session.is_none() {
        toggle_connection(s, tx);
    }
}

pub(super) fn run_command(s: &mut State, tx: &mut Tx) {
    let Some(cmd) = take_command(s) else { return };
    s.submit(Kind::Command, format!("$ {cmd}"), Job::Command(cmd), tx);
}

/// 입력칸의 명령을 꺼내 기록에 넣고 입력칸을 비운다. 비어 있으면 None.
fn take_command(s: &mut State) -> Option<String> {
    let cmd = s.command.text.trim().to_string();
    if cmd.is_empty() {
        return None;
    }
    if s.history.last() != Some(&cmd) {
        if s.history.len() >= MAX_HISTORY {
            s.history.remove(0);
        }
        s.history.push(cmd.clone());
    }
    s.history_pos = None;
    s.command.clear();
    Some(cmd)
}

/// 고른 서버에 새 터미널 창으로 접속해 입력한 명령을 실행한다 (끝나면 그 창에 셸이 남는다).
/// 입력이 비어 있으면 셸만 연다. 이 프로그램의 세션과는 따로 접속한다.
pub(super) fn open_terminal(s: &mut State, _: &mut Tx) {
    s.notice = None;
    let (target, addr) = match s.target() {
        Ok(t) => t,
        Err(e) => {
            s.notice = Some(e);
            return;
        }
    };
    let cmd = s.command.text.trim().to_string();
    match ssh::open_terminal(&target, &format!("ssh_rune — {addr}"), &cmd) {
        Ok(()) => {
            take_command(s);
            let what = if cmd.is_empty() { String::new() } else { format!(": {cmd}") };
            s.push_log(format!("[*] Opened a terminal on {addr}{what}"));
        }
        Err(e) => s.notice = Some(e),
    }
}

/// 명령 입력칸의 위/아래 화살표: 실행했던 명령을 차례로 불러온다 (셸처럼).
/// 맨 아래에서 더 내려가면 불러오기 전에 입력하던 내용으로 돌아간다.
pub(super) fn command_history_key(s: &mut State, ev: &KeyEvent, _: &mut Tx) -> bool {
    if ev.mods != Mods::default() || s.history.is_empty() {
        return false;
    }
    let next = match (&ev.key, s.history_pos) {
        (Key::Up, None) => {
            s.history_draft = s.command.text.clone();
            Some(s.history.len() - 1)
        }
        (Key::Up, Some(i)) => Some(i.saturating_sub(1)),
        (Key::Down, Some(i)) if i + 1 < s.history.len() => Some(i + 1),
        (Key::Down, Some(_)) => None,
        _ => return false,
    };
    let text = next.map_or_else(|| std::mem::take(&mut s.history_draft), |i| s.history[i].clone());
    s.history_pos = next;
    s.command.text = text;
    let end = s.command.text.len();
    s.command.set_caret(end);
    true
}

/// 등록 명령 목록에서 고른 명령을 입력칸에 채운다. 실행은 Run / Enter 로 한다.
pub(super) fn fill_command(s: &mut State, cmd: &str, tx: &mut Tx) {
    s.history_pos = None;
    s.command.text = cmd.to_string();
    let end = s.command.text.len();
    s.command.set_caret(end);
    tx.focus("command", false);
}

/// 파일 고르기 → 고른 파일들을 서버의 홈 디렉터리에 올린다 (scp, 세션과 따로 접속).
pub(super) fn pick_upload(s: &mut State, tx: &mut Tx) {
    s.notice = None;
    if let Err(e) = s.target() {
        s.notice = Some(e);
        return;
    }
    let options = FileDialogOptions { title: "Files to upload to the server's home directory".into(), ..Default::default() };
    tx.open_files(options, |s: &mut State, result, tx| match result {
        Ok(Some(files)) if !files.is_empty() => upload(s, files, tx),
        Ok(_) => {}
        Err(e) => s.notice = Some(format!("Cannot open the file dialog: {e}")),
    });
}

fn upload(s: &mut State, files: Vec<PathBuf>, tx: &mut Tx) {
    let (target, addr) = match s.target() {
        Ok(t) => t,
        Err(e) => {
            s.notice = Some(e);
            return;
        }
    };
    let names: Vec<String> = files.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    let bytes: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    let id = s.push_entry(Kind::Upload, format!("{} → {addr}:~/", names.join(", ")));
    tx.scroll_to_bottom("output");
    let handle = s.handle.clone();
    thread::spawn(move || {
        let line_handle = handle.clone();
        let result = ssh::upload(&target, &files, |line| {
            line_handle.update(move |s, _| {
                if let Some(e) = s.entry_mut(id) {
                    e.append(&line);
                }
            });
        });
        handle.update(move |s, _| {
            let Some(e) = s.entry_mut(id) else { return };
            match result {
                Ok(0) => {
                    e.append(&format!("Uploaded {} file(s), {bytes} bytes, to the home directory", names.len()));
                    e.status = Status::Exit(0);
                }
                Ok(code) => e.status = Status::Exit(code),
                Err(msg) => {
                    e.append(&msg);
                    e.status = Status::Failed;
                }
            }
        });
    });
}

pub(super) fn run_script(s: &mut State, label: &str, tx: &mut Tx) {
    let prepared = (|| {
        let cfg = s.config.as_ref().map_err(Clone::clone)?;
        let script = cfg.script(label).ok_or_else(|| format!("No script '{label}' in the config"))?;
        let dir = config::scripts_dir(s.config_path.as_deref().ok_or("Config file location is unknown")?);
        let path = dir.join(&script.file);
        let body = std::fs::read_to_string(&path).map_err(|e| format!("Script {}: {e}", path.display()))?;
        Ok::<_, String>((format!("{} ({})", script.label, script.file), Job::Script { name: script.file.clone(), body }))
    })();
    match prepared {
        Ok((title, job)) => s.submit(Kind::Script, title, job, tx),
        Err(e) => s.notice = Some(e),
    }
}

/// 창 어디서든 Ctrl+C: 작업이 실행 중이면 터미널에서처럼 중단한다 ([`State::interrupt`]).
/// 고른 글자가 있으면 (결과 글자나 입력칸 글자) 평소대로 복사하게 둔다. macOS 의 ⌘C 는 언제나 복사다.
pub(super) fn interrupt_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let c = match &ev.key {
        Key::Command(c) => *c == 'c',
        Key::Text(t) => t.eq_ignore_ascii_case("c"),
        _ => false,
    };
    if !(c && ev.mods.ctrl && !ev.mods.alt && !ev.mods.shift) || s.active.is_empty() || tx.text_selection().is_some() {
        return false;
    }
    let field = match tx.focused() {
        _ if !tx.text_focused() => None,
        Some("command") => Some(&s.command),
        Some("user") => Some(&s.user),
        Some("password") => Some(&s.password),
        _ => None,
    };
    if field.is_some_and(|f| !f.selected().is_empty()) {
        return false;
    }
    s.interrupt();
    true
}
