//! ssh / scp 명령 만들기: 공통 옵션, 인증(SSH_ASKPASS), Windows 콘솔 숨김.

use std::io::{self, Write};
use std::process::Command;

use super::{Auth, Target};

/// ssh / scp 공통 옵션: 연결 제한 시간, 호스트 키, 인증 방식, 포트, 키 파일, 콘솔 숨김.
/// port_flag: ssh 는 "-p", scp 는 "-P". interactive: 사용자가 보는 터미널에서 실행한다 (키 인증이 안 되면
/// ssh 가 비밀번호를 물어도 된다: BatchMode 를 켜지 않는다).
pub(super) fn base_command(program: &str, t: &Target, port_flag: &str, interactive: bool) -> Result<Command, String> {
    let mut cmd = Command::new(program);
    cmd.args(["-o", &format!("ConnectTimeout={}", t.timeout)]);
    if t.accept_new_host_key {
        cmd.args(["-o", "StrictHostKeyChecking=accept-new"]);
    }
    match &t.auth {
        Auth::KeyOnly if interactive => {}
        Auth::KeyOnly => {
            cmd.args(["-o", "BatchMode=yes"]);
        }
        Auth::Password(password) => {
            let exe = std::env::current_exe().map_err(|e| format!("cannot locate this program for SSH_ASKPASS: {e}"))?;
            // 틀린 비밀번호를 같은 값으로 거듭 시도하지 않는다
            cmd.args(["-o", "NumberOfPasswordPrompts=1"]);
            cmd.env("SSH_ASKPASS", exe).env("SSH_ASKPASS_REQUIRE", "force").env(ASKPASS_ENV, password);
        }
    }
    hide_console(&mut cmd);
    if let Some(p) = t.port {
        cmd.args([port_flag, &p.to_string()]);
    }
    if let Some(i) = &t.identity {
        cmd.args(["-i", i]);
    }
    Ok(cmd)
}

pub(super) fn build_ssh_command(t: &Target) -> Result<Command, String> {
    let mut cmd = base_command("ssh", t, "-p", false)?;
    // 접속을 오래 붙잡고 있으므로 끊긴 연결을 알아채게 한다
    cmd.args(["-T", "-o", "ServerAliveInterval=30"]);
    if !t.user.is_empty() {
        cmd.args(["-l", &t.user]);
    }
    cmd.args([t.host.as_str(), "sh"]);
    Ok(cmd)
}

/// Auth::Password 의 값을 askpass 로 띄운 자신에게 넘기는 환경 변수.
const ASKPASS_ENV: &str = "SSH_RUNE_ASKPASS";

/// ssh 가 SSH_ASKPASS 로 이 실행 파일을 띄웠으면 질문(첫 인자)에 답하고 true 를 돌려준다.
/// 비밀번호/키 암호 질문에는 [`Auth::Password`] 값을, 호스트 키 확인(yes/no) 질문에는 "no" 를 답한다.
pub fn serve_askpass() -> bool {
    let Some(password) = std::env::var_os(ASKPASS_ENV) else { return false };
    let confirm = std::env::args_os().nth(1).is_some_and(|p| p.to_string_lossy().contains("(yes/no"));
    let answer = if confirm { "no".into() } else { password.to_string_lossy() };
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{answer}").and_then(|()| out.flush());
    true
}

/// Windows: 콘솔 없는 GUI 프로그램이 띄운 ssh 가 콘솔 창을 만들지 않게 한다.
pub(super) fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}
