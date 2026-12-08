//! 원격 출력의 ANSI 제어 문자: 색·굵게 같은 글자 모양(SGR, `ESC[…m`)은 스타일 구간으로 바꾸고,
//! 커서 이동 같은 나머지 제어 문자는 지운다. 화면에는 순수 글자와 구간이 남는다 (복사하면 글자만).

use std::ops::Range;

use rune::{Color, Span};

/// 터미널 색: 0-15 는 테마 팔레트, 16-255 는 xterm 256색, 그 밖은 24비트.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ansi {
    Idx(u8),
    Rgb(u8, u8, u8),
}

/// 글자 모양. 기본값은 아무 모양도 없는 보통 글자.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Style {
    pub fg: Option<Ansi>,
    pub bg: Option<Ansi>,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub inverse: bool,
}

/// 보통 글자가 아닌 구간 (글자의 바이트 범위)
#[derive(Clone, PartialEq, Debug)]
pub struct Run {
    pub range: Range<usize>,
    pub style: Style,
}

/// 출력 한 줄을 해석해 글자는 `text` 끝에, 모양 구간은 `runs` 끝에 붙인다.
/// `style` 은 다음 줄로 이어진다 (터미널처럼 리셋할 때까지 유지).
/// `\r` 은 줄 처음으로 돌아가 이 줄에 붙인 것을 지우고 (진행률 표시), `\b` 는 앞 글자를 지운다.
pub fn push_line(line: &str, style: &mut Style, text: &mut String, runs: &mut Vec<Run>) {
    let line_start = text.len();
    let b = line.as_bytes();
    let mut i = 0;
    let mut plain = 0; // 아직 붙이지 않은 보통 글자의 시작
    while i < b.len() {
        let c = b[i];
        if (c >= 0x20 && c != 0x7f) || c == b'\t' {
            i += 1;
            continue;
        }
        emit(&line[plain..i], style, text, runs);
        i = match c {
            0x1b => skip_escape(line, i, style),
            b'\r' => {
                clip(text, runs, line_start);
                i + 1
            }
            0x08 => {
                if text.len() > line_start {
                    text.pop();
                    let len = text.len();
                    clip(text, runs, len);
                }
                i + 1
            }
            _ => i + 1,
        };
        plain = i;
    }
    emit(&line[plain..], style, text, runs);
}

/// `ESC` 로 시작하는 제어 순서를 건너뛰고 (SGR 이면 모양을 바꾸고) 그다음 위치를 돌려준다.
/// 줄 안에서 끝나지 않은 순서는 줄 끝까지 버린다.
fn skip_escape(line: &str, esc: usize, style: &mut Style) -> usize {
    let b = line.as_bytes();
    let end = b.len();
    match b.get(esc + 1) {
        // CSI: ESC [ 매개변수(0x30-0x3F) 중간(0x20-0x2F) 끝(0x40-0x7E)
        Some(b'[') => {
            let start = esc + 2;
            let mut j = start;
            while j < end && (0x30..=0x3f).contains(&b[j]) {
                j += 1;
            }
            let params_end = j;
            while j < end && (0x20..=0x2f).contains(&b[j]) {
                j += 1;
            }
            if j >= end {
                return end;
            }
            // `ESC[?…m` 같은 사설 순서는 모양이 아니다
            let private = b.get(start).is_some_and(|c| (b'<'..=b'?').contains(c));
            if b[j] == b'm' && params_end == j && !private {
                apply_sgr(&line[start..params_end], style);
            }
            j + 1
        }
        // OSC (창 제목 등), DCS, SOS, PM, APC: BEL 또는 ESC \ 까지
        Some(b']' | b'P' | b'X' | b'^' | b'_') => {
            let mut j = esc + 2;
            while j < end {
                match b[j] {
                    0x07 => return j + 1,
                    0x1b if b.get(j + 1) == Some(&b'\\') => return j + 2,
                    _ => j += 1,
                }
            }
            end
        }
        // 그 밖: ESC 중간(0x20-0x2F)… 끝 한 글자 (문자 집합 선택 `ESC ( B` 등)
        Some(_) => {
            let mut j = esc + 1;
            while j < end && (0x20..=0x2f).contains(&b[j]) {
                j += 1;
            }
            (j + 1).min(end)
        }
        None => end,
    }
}

fn apply_sgr(params: &str, style: &mut Style) {
    let mut it = params.split([';', ':']).map(|p| p.parse::<u16>().unwrap_or(0));
    while let Some(p) = it.next() {
        match p {
            0 => *style = Style::default(),
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            4 => style.underline = true,
            7 => style.inverse = true,
            22 => (style.bold, style.dim) = (false, false),
            23 => style.italic = false,
            24 => style.underline = false,
            27 => style.inverse = false,
            30..=37 => style.fg = Some(Ansi::Idx((p - 30) as u8)),
            39 => style.fg = None,
            40..=47 => style.bg = Some(Ansi::Idx((p - 40) as u8)),
            49 => style.bg = None,
            90..=97 => style.fg = Some(Ansi::Idx((p - 90 + 8) as u8)),
            100..=107 => style.bg = Some(Ansi::Idx((p - 100 + 8) as u8)),
            38 | 48 => {
                let color = match it.next() {
                    Some(5) => it.next().map(|n| Ansi::Idx(n.min(255) as u8)),
                    Some(2) => {
                        let mut ch = || it.next().map_or(0, |v| v.min(255) as u8);
                        Some(Ansi::Rgb(ch(), ch(), ch()))
                    }
                    _ => None,
                };
                if p == 38 { style.fg = color } else { style.bg = color }
            }
            _ => {}
        }
    }
}

fn emit(s: &str, style: &Style, text: &mut String, runs: &mut Vec<Run>) {
    if s.is_empty() {
        return;
    }
    let start = text.len();
    text.push_str(s);
    if *style == Style::default() {
        return;
    }
    match runs.last_mut() {
        Some(last) if last.range.end == start && last.style == *style => last.range.end = text.len(),
        _ => runs.push(Run { range: start..text.len(), style: *style }),
    }
}

/// 글자를 `len` 바이트로 줄이고 그 뒤로 넘어간 구간을 자른다.
fn clip(text: &mut String, runs: &mut Vec<Run>, len: usize) {
    text.truncate(len);
    while runs.last().is_some_and(|r| r.range.start >= len) {
        runs.pop();
    }
    if let Some(last) = runs.last_mut() {
        last.range.end = last.range.end.min(len);
    }
}

/// 구간을 화면용 Span 으로. `fg` / `bg` 는 테마의 기본 글자색 / 배경색 (반전과 흐리게에 쓴다).
pub fn spans(runs: &[Run], dark: bool, fg: Color, bg: Color) -> Vec<Span> {
    runs.iter()
        .map(|r| {
            let s = r.style;
            let mut color = s.fg.map(|c| resolve(c, dark));
            // 배경색은 두 테마 모두 밝은 쪽 팔레트: 밝은 테마의 짙은 글자색 팔레트로 칠하면 그 위 글자가 묻힌다
            let mut back = s.bg.map(|c| resolve(c, true));
            if s.inverse {
                (color, back) = (Some(back.unwrap_or(bg)), Some(color.unwrap_or(fg)));
            }
            if s.dim {
                color = Some(color.unwrap_or(fg).alpha(0.6));
            }
            Span {
                weight: s.bold.then_some(700.0),
                color,
                bg: back,
                underline: s.underline.then(|| color.unwrap_or(fg)),
                italic: s.italic,
                ..Span::new(r.range.start, r.range.end)
            }
        })
        .collect()
}

/// 기본 16색: 어두운 / 밝은 배경에서 읽기 좋은 값 (GitHub 터미널 팔레트)
const DARK16: [u32; 16] = [
    0x484f58, 0xff7b72, 0x3fb950, 0xd29922, 0x58a6ff, 0xbc8cff, 0x39c5cf, 0xb1bac4,
    0x6e7681, 0xffa198, 0x56d364, 0xe3b341, 0x79c0ff, 0xd2a8ff, 0x56d4dd, 0xffffff,
];
const LIGHT16: [u32; 16] = [
    0x24292f, 0xcf222e, 0x116329, 0x4d2d00, 0x0969da, 0x8250df, 0x1b7c83, 0x6e7781,
    0x57606a, 0xa40e26, 0x1a7f37, 0x633c01, 0x218bff, 0xa475f9, 0x3192aa, 0x8c959f,
];

fn resolve(c: Ansi, dark: bool) -> Color {
    match c {
        Ansi::Idx(n @ 0..=15) => {
            let v = if dark { DARK16 } else { LIGHT16 }[n as usize];
            srgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
        }
        // 6×6×6 색 정육면체
        Ansi::Idx(n @ 16..=231) => {
            let level = |k: u8| if k == 0 { 0 } else { 55 + 40 * k };
            let n = n - 16;
            srgb(level(n / 36), level(n / 6 % 6), level(n % 6))
        }
        // 회색 24단계
        Ansi::Idx(n) => {
            let v = 8 + 10 * (n - 232);
            srgb(v, v, v)
        }
        Ansi::Rgb(r, g, b) => srgb(r, g, b),
    }
}

/// sRGB 8비트 → Rune 의 선형 색
fn srgb(r: u8, g: u8, b: u8) -> Color {
    let lin = |v: u8| {
        let c = v as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Color { r: lin(r), g: lin(g), b: lin(b), a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(lines: &[&str]) -> (String, Vec<Run>) {
        let (mut style, mut text, mut runs) = (Style::default(), String::new(), Vec::new());
        for (i, l) in lines.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            push_line(l, &mut style, &mut text, &mut runs);
        }
        (text, runs)
    }

    fn fg(n: u8) -> Style {
        Style { fg: Some(Ansi::Idx(n)), ..Style::default() }
    }

    #[test]
    fn ls_colors_become_runs_and_plain_text() {
        // GNU ls --color: 굵은 파랑 디렉터리, 끝의 ESC[K 지우기, 한글 이름
        let (text, runs) = parse(&["drwxr-xr-x 2 a a 6 \x1b[0m\x1b[01;34m문서\x1b[0m", "-rwxr-xr-x 1 \x1b[01;32mrun.sh\x1b[0m\x1b[K"]);
        assert_eq!(text, "drwxr-xr-x 2 a a 6 문서\n-rwxr-xr-x 1 run.sh");
        let dir = text.find("문서").unwrap();
        let exe = text.find("run.sh").unwrap();
        assert_eq!(runs, vec![
            Run { range: dir..dir + "문서".len(), style: Style { bold: true, ..fg(4) } },
            Run { range: exe..exe + 6, style: Style { bold: true, ..fg(2) } },
        ]);
    }

    #[test]
    fn style_carries_over_lines_until_reset() {
        let (text, runs) = parse(&["\x1b[31ma", "b\x1b[mc"]);
        assert_eq!(text, "a\nbc");
        assert_eq!(runs, vec![Run { range: 0..1, style: fg(1) }, Run { range: 2..3, style: fg(1) }]);
    }

    #[test]
    fn extended_colors_and_attribute_resets() {
        let (_, runs) = parse(&["\x1b[38;5;208;48;2;1;2;3;1;4mx\x1b[22;24;39;49my"]);
        let x = Style { fg: Some(Ansi::Idx(208)), bg: Some(Ansi::Rgb(1, 2, 3)), bold: true, underline: true, ..Style::default() };
        assert_eq!(runs, vec![Run { range: 0..1, style: x }]);
    }

    #[test]
    fn carriage_return_backspace_and_other_controls() {
        // 진행률: 마지막 \r 뒤만 남는다. man 의 겹쳐 쓰기 b\bb, 창 제목 OSC, 커서 이동, BEL, 끝나지 않은 CSI
        let (text, runs) = parse(&["\x1b[32m 10%\r 100%\x1b[0m done", "b\x08bold \x1b]0;title\x07\x1b[2J\x1b[?25lok\x07 \x1b(Bend\x1b[3"]);
        assert_eq!(text, " 100% done\nbold ok end");
        assert_eq!(runs, vec![Run { range: 0..5, style: fg(2) }]);
    }
}
