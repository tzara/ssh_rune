//! 새 터미널 창: 세션과 따로 ssh 로 접속해 명령을 실행하고, 그 창에 대화형 셸을 남긴다.

use std::process::{Command, Stdio};

use super::Target;
use super::command::{base_command, hide_console};
use super::remote::sh_quote;

/// 새 터미널 창에서 이 대상에 접속한다 (이 프로그램의 세션과는 따로). 창은 Windows 의 기본 터미널 앱으로 열린다.
/// command 가 있으면 그 창의 대화형 셸에서 입력한 것처럼 실행하고 ([`terminal_request`]) 접속은 그대로 남아
/// 이어서 명령을 입력할 수 있다. 없으면 셸만 연다.
/// 키 인증이 안 되면 ssh 가 창에서 비밀번호를 묻는다 ([`Auth::Password`](super::Auth::Password) 면 그 값으로 답한다).
pub fn open_terminal(t: &Target, title: &str, command: &str) -> Result<(), String> {
    let mut ssh = base_command("ssh", t, "-p", true)?;
    if !t.user.is_empty() {
        ssh.args(["-l", &t.user]);
    }
    if command.is_empty() {
        ssh.arg(&t.host);
    } else {
        ssh.args(["-t", t.host.as_str(), &terminal_request(command)]);
    }
    spawn_in_console(&ssh, title)
}

/// 새 터미널의 셸이 시작할 때 읽는 파일 (`bash --rcfile`). `@CMD@` 자리에 sh 인용한 명령이 들어간다.
///
/// bash 가 하나만 뜬다: 로그인 셸처럼 프로필(그 안에서 보통 ~/.bashrc)을 읽고, 명령을 프롬프트와 함께 보인 뒤
/// 실행하고, 그대로 대화형 셸로 남는다. 그래서 alias·색이 그대로고, `cd` 가 이어지고, Ctrl+C 는 명령만 멈춘다
/// (시작 파일을 읽다 Ctrl+C 를 받은 bash 는 나머지를 건너뛰고 프롬프트를 띄운다).
/// 명령을 따로 띄운 `bash -ic` 에 맡기고 그 뒤 셸을 새로 띄우면, 그 bash 가 명령을 exec 할 때 (명령이 하나일 때)
/// 터미널의 전경 프로세스 그룹을 되돌리지 않아 새 셸이 터미널을 얻지 못하고 멈춘다.
///
/// 명령은 첫 프롬프트 때 기록에 넣는다 (`PROMPT_COMMAND` 를 한 번만 바꿔 둔다): bash 는 시작 파일을 다 읽은 뒤에
/// 기록 파일을 읽으므로 그 전에 넣으면 기록의 맨 앞으로 가서 ↑ 로 부를 수 없다.
/// 프롬프트 모양은 `${PS1@P}`(bash 4.4+)로 만들고, 그 전 bash 에서는 기본 모양 `사용자@호스트:디렉터리$` 로 흉내 낸다.
///
/// bash 가 없으면 이 파일을 `sh` 로 실행한다: 첫 줄에서 명령을 실행하고 (그동안 Ctrl+C 에 창이 닫히지 않게
/// `trap :`) 로그인 셸로 바뀐다. sh 는 명령을 하나씩 읽어 실행하므로 exec 뒤의 bash 문법은 읽지 않는다.
const TERMINAL_RC: &str = r#"if [ -z "$BASH_VERSION" ]; then rm -f "$0"; trap : INT; sh -c @CMD@; trap - INT; exec "${SHELL:-/bin/sh}" -l; fi
rm -f -- "${BASH_SOURCE[0]}"
[ -r /etc/profile ] && . /etc/profile
for __f in ~/.bash_profile ~/.bash_login ~/.profile; do if [ -r "$__f" ]; then . "$__f"; break; fi; done
unset __f
__ssh_rune_cmd=@CMD@
__ssh_rune_pc=$PROMPT_COMMAND
PROMPT_COMMAND='history -s "$__ssh_rune_cmd"; PROMPT_COMMAND=$__ssh_rune_pc; unset __ssh_rune_cmd __ssh_rune_pc; eval "$PROMPT_COMMAND"'
if (( BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 404 )); then eval 'printf "%s" "${PS1@P}"'
else __d=$PWD; case $__d in "$HOME"*) __d="~${__d#"$HOME"}";; esac; printf '%s@%s:%s$ ' "$USER" "${HOSTNAME%%.*}" "$__d"; unset __d; fi
printf '%s\n' "$__ssh_rune_cmd"
eval "$__ssh_rune_cmd"
"#;

/// 새 터미널에서 실행할 원격 명령. [`TERMINAL_RC`] 는 base64 로 실어 Windows cmd 와 원격 로그인 셸(bash, csh, fish 등)의
/// 따옴표 규칙을 모두 피한다: 원격에서 풀어 임시 파일에 쓰고 그 파일로 bash 를 (없으면 sh 를) 띄운다.
/// 큰따옴표를 쓰지 않는다: Windows 명령줄에서 cmd 의 따옴표 짝이 깨진다 ([`win_quote`]).
fn terminal_request(command: &str) -> String {
    let rc = TERMINAL_RC.replace("@CMD@", &sh_quote(command));
    format!(
        "sh -c 'f=$(mktemp) && echo {} | base64 -d >$f && \
         if command -v bash >/dev/null 2>&1; then exec bash --rcfile $f -i; else exec sh $f; fi'",
        base64(rc.as_bytes())
    )
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            out.push(if i <= chunk.len() { TABLE[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// ssh 명령(프로그램, 인자, 환경 변수)을 새 콘솔 창에서 띄우고 기다리지 않는다.
/// 직접 CREATE_NEW_CONSOLE 로 띄우면 이 프로그램에 표준 입출력이 있을 때 (터미널에서 실행, 디버그 빌드)
/// 새 창이 그것을 물려받아 입력을 받지 못한다. `cmd /c start` 는 새 창에 그 창의 입출력을 준다.
#[cfg(windows)]
fn spawn_in_console(ssh: &Command, title: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // /d: AutoRun 을 건너뛴다, /v:off: ! 를 그대로 둔다. start 의 첫 따옴표 인자는 창 제목이다.
    let mut line = format!("/d /v:off /c start {}", win_quote(&title.replace('"', ""))?);
    for arg in std::iter::once(ssh.get_program()).chain(ssh.get_args()) {
        line.push(' ');
        line.push_str(&win_quote(&arg.to_string_lossy())?);
    }
    let mut cmd = Command::new("cmd");
    cmd.raw_arg(line);
    for (key, value) in ssh.get_envs() {
        match value {
            Some(v) => cmd.env(key, v),
            None => cmd.env_remove(key),
        };
    }
    hide_console(&mut cmd);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().map(drop).map_err(|e| format!("cannot start cmd: {e}"))
}

#[cfg(not(windows))]
fn spawn_in_console(_: &Command, _: &str) -> Result<(), String> {
    Err("Opening a terminal is supported on Windows only".into())
}

/// Windows 명령줄 인자 하나를 큰따옴표로 감싼다 (MSVCRT 규칙: 닫는 따옴표 앞의 역슬래시는 두 배로).
/// 따옴표 안이라 cmd 가 `&`, `|`, `<`, `>`, `^` 를 해석하지 않는다. 큰따옴표가 든 값은 cmd 의 따옴표 짝을
/// 깨뜨리므로 받지 않는다.
#[cfg(windows)]
fn win_quote(s: &str) -> Result<String, String> {
    if s.contains('"') {
        return Err(format!("cannot pass a value containing '\"' to the terminal: {s}"));
    }
    let trailing = s.len() - s.trim_end_matches('\\').len();
    Ok(format!("\"{s}{}\"", "\\".repeat(trailing)))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn terminal_request_runs_the_command_in_a_shell_that_stays() {
        assert_eq!([base64(b"Man"), base64(b"Ma"), base64(b"M"), base64(b"")], ["TWFu", "TWE=", "TQ==", ""]);
        // Windows 명령줄과 cmd 를 지나도 되는 모양: 큰따옴표와 % 가 없다
        let cmd = r#"cd / && echo "a & b | c" '%PATH%' "it's" $((1+2)); printf '%s\n' x>&2"#;
        let request = terminal_request(cmd);
        assert!(!request.contains(['"', '%']), "{request}");
        // 원격 로그인 셸 대신 로컬 sh. 빈 HOME 에서 (사용자 시작 파일 없이), 명령 뒤에 셸이 남아 다음 입력을
        // 같은 디렉터리에서 받고, 명령이 기록에 들어갔는지 본다. HOME 과 PATH 는 sh 안에서 정한다: MSYS 는
        // Windows 프로세스가 넘긴 HOME 을 경로로 바꾸고, Windows PATH 에서는 bash 가 WSL 의 bash.exe 일 수 있다.
        let mut child = Command::new("sh")
            .args(["-c", &format!("HOME=$(mktemp -d); PATH=/usr/bin:/bin:$PATH; export HOME PATH; {request}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("this test needs `sh` on PATH");
        child.stdin.take().unwrap().write_all(b"echo \"still here in $PWD\"; history 2\n").unwrap();
        let out = child.wait_with_output().unwrap();
        let out = String::from_utf8_lossy(&out.stdout).replace('\r', "");
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines.iter().any(|l| l.ends_with(cmd) && !l.trim_start().starts_with(char::is_numeric)), "command shown: {out}");
        assert!(lines.contains(&"a & b | c %PATH% it's 3"), "command output: {out}");
        assert!(lines.contains(&"still here in /"), "shell stays in the command's directory: {out}");
        assert!(lines.iter().any(|l| l.trim_start().starts_with(char::is_numeric) && l.ends_with(cmd)), "command in history: {out}");
    }
}
