//! 화면 만들기: 상태 → 요소 트리 (`view`). 상태를 바꾸는 일은 `actions` 의 함수에 맡긴다.

use rune::tok::{self, Theme, radius, type_};
use rune::{Cx, El, ScrollSpec, TextStyle, Tx, col, el, row, text};
use rune_kit::{Kit, Placement, Select, SelectAppearance};

use super::actions::{
    command_history_key, connect_on_enter, cycle_theme, fill_command, open_terminal, pick_upload, run_command, run_script,
    toggle_connection, toggle_open,
};
use super::widgets::{MONO, button, caption, card, checkbox, field, input_height, red};
use super::{Conn, Entry, Kind, State, Status};
use crate::{ansi, config};

/// 선택 상자 목록의 너비 (창보다 넓으면 창에 맞춰진다)
const MENU_WIDTH: f32 = 640.0;
/// 결과 오른쪽 등록 명령 목록의 너비
const COMMANDS_WIDTH: f32 = 220.0;

/// 호스트 선택 상자의 한 줄: 이름 — 주소 · 설명
fn host_option(h: &config::Host) -> String {
    let mut s = format!("{}  —  {}", h.name, h.host);
    if !h.description.is_empty() {
        s += &format!(" · {}", h.description);
    }
    s
}

/// 스크립트 선택 상자의 한 줄: 라벨 — 설명
fn script_option(x: &config::Script) -> String {
    if x.description.is_empty() { x.label.clone() } else { format!("{}  —  {}", x.label, x.description) }
}

/// `waiting`: 앞의 작업이 끝나기를 기다리는 중인지
fn entry_view(t: &Theme, dark: bool, e: &Entry, waiting: bool) -> El {
    let (status, color) = match e.status {
        Status::Running if waiting => ("Queued".to_string(), t.text_secondary),
        Status::Running if matches!(e.kind, Kind::Upload) => ("Uploading…".to_string(), t.text_secondary),
        Status::Running if e.interrupted => ("Interrupting…".to_string(), tok::accent(3, dark)),
        Status::Running => ("Running…".to_string(), t.text_secondary),
        Status::Exit(0) => ("Exit 0".to_string(), tok::accent(4, dark)),
        Status::Exit(code) if e.interrupted => (format!("Interrupted ({code})"), tok::accent(3, dark)),
        Status::Exit(code) => (format!("Exit {code}"), red(dark)),
        Status::Aborted => ("Aborted".to_string(), tok::accent(3, dark)),
        Status::Cancelled => ("Cancelled".to_string(), t.text_secondary),
        Status::Failed => ("Failed".to_string(), red(dark)),
    };
    // Rune 기본 선택색(흰색 20%)은 배경과 잘 구분되지 않아 강조색으로 칠한다
    let selection = tok::accent(0, dark).alpha(0.45);
    let head = row().w_full().gap(10.0).center_y()
        .child(caption(t, e.kind.label()).w(60.0))
        .child(text(e.title.clone()).font(MONO).color(t.text).selectable(true).selection_color(selection).wrap().grow(1.0).shrink())
        .child(el().h(20.0).px(8.0).center().radius(10.0).fill(color.alpha(0.18))
            .child(text(status).font(type_::LABEL).color(color)));
    let mut body = if e.output.is_empty() && !matches!(e.status, Status::Running) {
        "(no output)".to_string()
    } else {
        e.output.clone()
    };
    if e.truncated {
        body.push_str("\n… (output too long; the rest was dropped)");
    }
    let mut item = col().key(format!("entry-{}", e.id)).w_full().gap(6.0).child(head);
    if !body.is_empty() {
        item = item.child(text(body).font(MONO).color(t.text).spans(ansi::spans(&e.runs, dark, t.text, t.bg))
            .selectable(true).selection_color(selection).wrap().w_full()
            .padding(10.0).radius(radius::SM).fill(t.bg));
    }
    item
}

/// 결과 오른쪽의 등록 명령 목록: 제목을 누르면 명령이 입력칸에 채워진다 (마우스를 올리면 명령이 보인다).
fn commands_panel(t: &Theme, commands: &[config::Command]) -> El {
    let mut list = col().w_full().gap(2.0);
    if commands.is_empty() {
        list = list.child(text("No [[commands]] in the config").font(type_::BODY).color(t.text_secondary).wrap().w_full());
    }
    for (i, c) in commands.iter().enumerate() {
        let cmd = c.command.clone();
        list = list.child(row().key(format!("cmd-{i}")).role("button").label(c.title.clone()).help(c.command.clone())
            .w_full().px(8.0).py(6.0).center_y().radius(radius::SM).hover(t.control_off).press(t.press)
            .child(text(c.title.clone()).font(type_::BODY).color(t.text).grow(1.0).shrink().truncate())
            .on_press_tx(move |s: &mut State, tx: &mut Tx| fill_command(s, &cmd, tx)));
    }
    col().w(COMMANDS_WIDTH).min_h(0.0).padding(10.0).gap(8.0).radius(radius::LG).fill(t.card).border(1.0, t.card_border)
        .child(caption(t, "Commands (click to fill)"))
        .child(col().key("commands").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
}

pub(super) fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = match s.theme {
        config::Theme::System => cx.system_dark(),
        config::Theme::Light => false,
        config::Theme::Dark => true,
    };
    let t = tok::theme(dark);
    let k = Kit::neutral(dark);
    let accent = tok::accent(0, dark);
    let mut layer = Vec::new();
    let cfg = s.config.as_ref().ok();

    let config_line = match (&s.config, &s.config_path) {
        (Ok(_), Some(p)) => text(format!("Config: {}", p.display())).font(type_::BODY).color(t.text_secondary),
        (Err(e), _) => text(e.clone()).font(type_::BODY).color(red(dark)),
        (Ok(_), None) => text(""),
    };
    let theme_label = match s.theme {
        config::Theme::System => "Theme: System",
        config::Theme::Light => "Theme: Light",
        config::Theme::Dark => "Theme: Dark",
    };
    let header = row().w_full().gap(12.0).center_y()
        .child(text("SSH Runner").font(TextStyle::new(18.0, 650.0)).color(t.text))
        .child(config_line.grow(1.0).shrink().truncate())
        .child(button(&t, accent, "theme", theme_label, false, true, cycle_theme))
        .child(button(&t, accent, "reload", "Reload config", false, true, |s, _| s.reload_config()));

    // 접속
    let hosts = cfg.map_or(&[][..], |c| c.hosts.as_slice());
    let host_options: Vec<String> = hosts.iter().map(host_option).collect();
    let current_host = s.host.as_deref().and_then(|n| cfg?.host(n));
    let host_select = Select::new("host", &host_options)
        .label("Host")
        .placeholder(if hosts.is_empty() { "No hosts in the config" } else { "Choose a host" })
        .appearance(SelectAppearance::Field)
        .fill()
        .menu_width(MENU_WIDTH)
        .placement(Placement::BottomStart)
        .current(current_host.map(host_option).as_deref())
        .open(s.open == Some("host"))
        .disabled(hosts.is_empty())
        .on_toggle(|s: &mut State| toggle_open(s, "host"))
        .on_close(|s: &mut State| s.open = None)
        .on_choose(|s: &mut State, v: &str, _: &mut Tx| {
            s.open = None;
            let name = s.config.as_ref().ok().and_then(|c| c.hosts.iter().find(|h| host_option(h) == v)).map(|h| h.name.clone());
            if name.is_some() {
                s.select_host(name);
            }
        })
        .build(&k, &mut layer);

    let (conn_text, conn_color, conn_button) = match &s.conn {
        Conn::Off => ("Not connected — connects automatically when you run something".to_string(), t.text_secondary, "Connect"),
        Conn::Connecting => ("Connecting…".to_string(), t.text_secondary, "Cancel"),
        Conn::On(who) => (format!("Connected: {who}"), tok::accent(4, dark), "Disconnect"),
    };
    let connect = button(&t, accent, "connect", conn_button, s.session.is_none(), s.session.is_some() || s.host.is_some(), toggle_connection);
    let mut status = row().w_full().gap(8.0).center_y()
        .child(el().size(8.0, 8.0).radius(4.0).fill(conn_color))
        .child(text(conn_text).font(type_::BODY).color(conn_color));
    if let Some(h) = current_host {
        status = status.child(text(format!("· Address {}", h.address(s.user.text.trim()))).font(type_::BODY).color(t.text_secondary).shrink().truncate());
    }
    let conn_card = card(&t)
        .child(row().w_full().gap(10.0).items_end()
            .child(col().gap(5.0).grow(1.6).shrink().child(caption(&t, "Host")).child(input_height(host_select)))
            .child(field(&t, "User", "user", &s.user, "ssh config / local user", false, |s| &mut s.user, connect_on_enter, None).grow(0.7))
            .child(field(&t, "Password (empty: key auth)", "password", &s.password, "", true, |s| &mut s.password, connect_on_enter, None).grow(0.7))
            .child(el().h(32.0).center_y().child(checkbox(&t, accent, s.accept_new_host_key, "Accept new host key")))
            .child(connect))
        .child(status);

    // 실행
    let scripts = cfg.map_or(&[][..], |c| c.scripts.as_slice());
    let script_options: Vec<String> = scripts.iter().map(script_option).collect();
    let script_select = Select::new("script", &script_options)
        .label("Script")
        .placeholder(if scripts.is_empty() { "No scripts in the config" } else { "Choose a script to run" })
        .appearance(SelectAppearance::Field)
        .fill()
        .menu_width(MENU_WIDTH)
        .placement(Placement::BottomStart)
        .open(s.open == Some("script"))
        .disabled(scripts.is_empty())
        .on_toggle(|s: &mut State| toggle_open(s, "script"))
        .on_close(|s: &mut State| s.open = None)
        .on_choose(|s: &mut State, v: &str, tx: &mut Tx| {
            s.open = None;
            let label = s.config.as_ref().ok().and_then(|c| c.scripts.iter().find(|x| script_option(x) == v)).map(|x| x.label.clone());
            if let Some(label) = label {
                run_script(s, &label, tx);
            }
        })
        .build(&k, &mut layer);
    let can_run = !s.command.text.trim().is_empty();
    let run_card = card(&t)
        .child(row().w_full().gap(10.0).items_end()
            .child(field(&t, "Command (Enter to run, ↑↓ history)", "command", &s.command, "e.g. df -h   (cd carries over to the next command)", false, |s| &mut s.command, run_command, Some(command_history_key)).grow(1.2))
            .child(button(&t, accent, "run", "Run", true, can_run, run_command))
            .child(button(&t, accent, "terminal", "Open in terminal", false, s.host.is_some(), open_terminal))
            .child(col().gap(5.0).grow(1.0).shrink().child(caption(&t, "Script (runs when chosen)")).child(input_height(script_select)))
            .child(button(&t, accent, "upload", "Upload file…", false, s.host.is_some(), pick_upload)));

    // 결과
    let mut entries = col().w_full().gap(14.0);
    if s.entries.is_empty() {
        entries = entries.child(text("Nothing has run yet").font(type_::BODY).color(t.text_secondary));
    }
    for e in &s.entries {
        let waiting = s.active.iter().position(|&a| a == e.id).is_some_and(|i| i > 0);
        entries = entries.child(entry_view(&t, dark, e, waiting));
    }
    let output = col().key("output").grow(1.0).shrink().min_w(0.0).padding(14.0)
        .radius(radius::LG).fill(t.card).border(1.0, t.card_border)
        .scroll(ScrollSpec::stick_bottom()).child(entries);
    let commands = commands_panel(&t, cfg.map_or(&[][..], |c| c.commands.as_slice()));
    let results = row().w_full().grow(1.0).shrink().min_h(0.0).gap(10.0).child(output).child(commands);
    let mut output_head = row().w_full().gap(12.0).center_y()
        .child(text("Results").font(type_::TITLE).color(t.text));
    // 오류 한 줄은 결과 제목 옆에 (전체 내용은 접속 로그에)
    output_head = match &s.notice {
        Some(n) => output_head.child(text(n.clone()).font(type_::BODY).color(red(dark)).grow(1.0).shrink().truncate()),
        None => output_head.child(el().grow(1.0)),
    };
    if !s.active.is_empty() {
        // Ctrl+C 와 같다: 작업만 멈추고 접속은 그대로. 그래도 멈추지 않는 작업은 접속을 끊어 멈춘다.
        output_head = output_head
            .child(button(&t, accent, "interrupt", "Interrupt (Ctrl+C)", false, true, |s, _| s.interrupt()))
            .child(button(&t, accent, "stop", "Stop (disconnect)", false, true, |s, _| {
                s.disconnect("Stopped the running job (disconnected)");
            }));
    }
    // 결과만 지운다. 끝나지 않은 작업은 계속 실행되며 그 출력은 버린다.
    let output_head = output_head.child(button(&t, accent, "clear", "Clear", false, !s.entries.is_empty(), |s, _| s.entries.clear()));

    let log_text = if s.log.is_empty() { "(connection log)".to_string() } else { s.log.join("\n") };
    let log = col().key("log").w_full().h(64.0).padding(8.0).radius(radius::LG).fill(t.card).border(1.0, t.card_border)
        .scroll(ScrollSpec::stick_bottom())
        .child(text(log_text).font(MONO).color(t.text_secondary).selectable(true).wrap().w_full());

    let body = col().w_full().h_full().padding(14.0).gap(10.0).fill(t.bg)
        .child(header).child(conn_card).child(run_card).child(output_head).child(results).child(log);
    rune_kit::root(body, layer)
}
