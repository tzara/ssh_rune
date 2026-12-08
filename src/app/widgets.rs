//! 여러 곳에서 쓰는 화면 조각: 카드, 이름표, 입력칸, 체크박스, 버튼과 색·글꼴.

use rune::tok::{Family, Theme, radius, type_};
use rune::{Color, El, KeyEvent, TextEdit, TextStyle, Tx, col, el, oklch, row, text, text_input};

use super::State;

pub(super) const MONO: TextStyle = TextStyle::new(12.0, 400.0).family(Family::SystemMono);

pub(super) fn red(dark: bool) -> Color {
    oklch(if dark { 0.68 } else { 0.58 }, 0.19, 25.0)
}

pub(super) fn card(t: &Theme) -> El {
    col().w_full().gap(8.0).padding(12.0).radius(radius::LG).fill(t.card).border(1.0, t.card_border)
}

/// 선택 상자를 입력칸(32pt)과 같은 높이의 칸 가운데에 둔다: 같은 줄의 이름표가 맞춰진다.
pub(super) fn input_height(select: El) -> El {
    el().w_full().h(32.0).center_y().child(select)
}

pub(super) fn caption(t: &Theme, label: &'static str) -> El {
    text(label).font(type_::LABEL).color(t.text_secondary)
}

/// 이름표가 붙은 한 줄 입력칸 (port_chk GUI 와 같은 모양). Return 은 submit.
#[allow(clippy::too_many_arguments)]
pub(super) fn field(
    t: &Theme,
    label: &'static str,
    key: &'static str,
    edit: &TextEdit,
    hint: &str,
    secure: bool,
    bind: fn(&mut State) -> &mut TextEdit,
    submit: fn(&mut State, &mut Tx),
    on_key: Option<fn(&mut State, &KeyEvent, &mut Tx) -> bool>,
) -> El {
    let mut input = text_input(edit, type_::BODY).key(key).label(label).single_line();
    if secure {
        input = input.secure();
    }
    if let Some(f) = on_key {
        input = input.on_input_key(f);
    }
    let input = input.placeholder(hint, t.text_secondary).color(t.text)
        .w_full().h(32.0).px(10.0).py(8.0).radius(radius::SM).fill(t.bg).border(1.0, t.separator)
        .on_edit(bind).on_submit(submit);
    col().gap(5.0).child(caption(t, label)).child(input)
}

pub(super) fn checkbox(t: &Theme, accent: Color, on: bool, label: &'static str) -> El {
    let mut mark = el().size(16.0, 16.0).radius(4.0).center().fill(if on { accent } else { t.control_off });
    if on {
        mark = mark.child(el().size(8.0, 8.0).radius(2.0).fill(t.knob));
    }
    row().key("accept-new").role("checkbox").label(label).checked(on).focusable(true).gap(8.0).center_y()
        .child(mark).child(text(label).font(type_::BODY).color(t.text))
        .on_press(|s: &mut State| s.accept_new_host_key = !s.accept_new_host_key)
}

/// 강조(primary) 또는 보통 버튼. 누를 수 없으면 on_press 를 달지 않는다.
pub(super) fn button(t: &Theme, accent: Color, key: &'static str, label: &'static str, primary: bool, enabled: bool, f: fn(&mut State, &mut Tx)) -> El {
    let (bg, fg) = match (enabled, primary) {
        (false, _) => (t.control_off, t.text_secondary),
        (true, true) => (accent, oklch(1.0, 0.0, 0.0)),
        (true, false) => (t.control_off, t.text),
    };
    let b = el().key(key).role("button").label(label).disabled(!enabled)
        .h(32.0).px(16.0).center().radius(radius::MD).fill(bg)
        .child(text(label).font(type_::TITLE).color(fg));
    if enabled { b.press(t.press).on_press_tx(f) } else { b.opacity(0.45) }
}
