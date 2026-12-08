//! 파일 올리기: scp 로 세션과 따로 접속해 원격 홈 디렉터리에 올린다.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::thread;

use super::command::base_command;
use super::{Target, for_each_line};

/// 로컬 파일들(한 디렉터리 안)을 원격 홈 디렉터리에 같은 이름으로 올린다. 같은 이름이 있으면 덮어쓴다.
/// scp 로 접속을 따로 열며 (인증 방식은 세션과 같다), 끝날 때까지 기다린다.
/// scp 의 메시지는 한 줄씩 on_line 으로 넘기고 종료 코드를 돌려준다.
pub fn upload(t: &Target, files: &[PathBuf], mut on_line: impl FnMut(String)) -> Result<i32, String> {
    let dir = files.first().and_then(|f| f.parent()).ok_or("no files to upload")?;
    let mut cmd = base_command("scp", t, "-P", false)?;
    // 파일이 있는 디렉터리에서 "./이름" 으로 넘긴다: "C:\..." 의 콜론을 원격 주소로 읽지 않게
    cmd.current_dir(dir);
    for f in files {
        let name = f.file_name().filter(|_| f.parent() == Some(dir));
        let name = name.ok_or_else(|| format!("files uploaded together must be in one directory: {}", f.display()))?;
        let mut arg = OsString::from("./");
        arg.push(name);
        cmd.arg(arg);
    }
    let host = if t.host.contains(':') { format!("[{}]", t.host) } else { t.host.clone() };
    cmd.arg(if t.user.is_empty() { format!("{host}:") } else { format!("{}@{host}:", t.user) });

    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            "'scp' executable not found".to_string()
        } else {
            format!("cannot start scp: {e}")
        }
    })?;
    // stdout 은 따로 읽는다: 한쪽 파이프가 차서 scp 가 멈추지 않게
    let stdout = child.stdout.take().expect("stdout is piped");
    let out = thread::spawn(move || {
        let mut lines = Vec::new();
        for_each_line(stdout, |l| lines.push(l));
        lines
    });
    for_each_line(child.stderr.take().expect("stderr is piped"), &mut on_line);
    for line in out.join().unwrap_or_default() {
        on_line(line);
    }
    let status = child.wait().map_err(|e| format!("cannot wait for scp: {e}"))?;
    Ok(status.code().unwrap_or(-1))
}
