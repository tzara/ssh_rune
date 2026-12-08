//! SSH 세션: 한 번 접속해 두고 명령과 스크립트를 차례로 실행한다.
//!
//! 접속 방식은 port_chk 와 같다: 로컬 `ssh` 명령을 띄우고, 비밀번호는 SSH_ASKPASS 로 이 실행 파일이
//! 답하며 (없으면 BatchMode 로 키 / ssh-agent 인증만), Windows 에서는 콘솔 창을 숨긴다.
//!
//! 원격에서는 `sh` 하나가 stdin 으로 요청을 받는다. 요청마다 자식 셸에서 실행하고 (stdin 은 /dev/null,
//! stderr 는 stdout 에 합침) 끝나면 세션마다 새로 만든 표식 줄 `<MARK> DONE <종료 코드>` 를 찍는다.
//! 명령의 마지막 작업 디렉터리는 기억해 두었다가 다음 요청을 거기서 시작한다 (`cd` 가 이어진다).
//!
//! 명령(스크립트 제외)은 원격이 Linux 이고 `script`(util-linux) 와 `bash` 가 있으면 가짜 터미널 안에서
//! `.bashrc` 를 읽은 대화형 bash 로 실행한다: MobaXterm 같은 터미널에서처럼 alias 와 `ls --color=auto` 등의
//! 색이 나온다. 그 밖에는 터미널 없이 `sh -c` 로 실행한다.
//!
//! 작업이 도는 동안에는 원격에서 감시자(`__watch`)가 같은 stdin 에서 한 줄씩 읽는다: `INT` 면 실행 중인
//! 작업에 Ctrl+C 를 보내고 ([`Session::interrupt`]), `END`(작업이 끝나 `DONE` 을 받은 뒤 보냄)면 끝난다.
//! 원격 sh 는 감시자가 끝나기를 기다렸다가 다음 요청을 읽으므로 두 쪽이 같은 줄을 읽는 일은 없다.
//!
//! 이 파일은 세션(접속, 작업 차례, 출력 나누기)을 맡고, 나머지는 하위 모듈에 있다.
//! - `remote`: 원격 sh 에 보내는 셸 코드 (`bootstrap`, 작업 요청, 감시자)
//! - `command`: ssh / scp 명령과 공통 옵션, 비밀번호 답하기 (`serve_askpass`)
//! - `terminal`: 새 터미널 창 (`open_terminal`)
//! - `upload`: scp 로 파일 올리기 (`upload`)

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

mod command;
mod remote;
mod terminal;
mod upload;

pub use command::serve_askpass;
pub use terminal::open_terminal;
pub use upload::upload;

use command::build_ssh_command;
use remote::{bootstrap, job_request, new_mark};

/// ssh 가 비밀번호/키 암호를 묻는 방식.
#[derive(Clone)]
pub enum Auth {
    /// 묻지 않는다 (`BatchMode=yes`): 키 / ssh-agent 인증만 시도한다.
    KeyOnly,
    /// 이 값으로 답한다. ssh 가 현재 실행 파일을 SSH_ASKPASS 로 실행하므로,
    /// `main` 첫머리에서 [`serve_askpass`] 를 호출해야 한다.
    Password(String),
}

/// 접속 대상.
#[derive(Clone)]
pub struct Target {
    /// 주소 또는 ~/.ssh/config 별칭
    pub host: String,
    pub port: Option<u16>,
    /// 비어 있으면 ssh 설정 / 로컬 사용자 이름
    pub user: String,
    pub identity: Option<String>,
    /// 연결 제한 시간(초)
    pub timeout: u64,
    pub auth: Auth,
    /// 처음 보는 호스트 키를 자동 수락 (`StrictHostKeyChecking=accept-new`)
    pub accept_new_host_key: bool,
}

/// 원격에서 실행할 일.
pub enum Job {
    /// 한 줄(또는 여러 줄) 셸 명령. 원격 `sh` 로 실행한다.
    Command(String),
    /// 스크립트 본문. 첫 줄 `#!` 의 인터프리터로 (없으면 `sh`) 실행하며, `name` 은 `$0` 이 된다.
    Script { name: String, body: String },
}

/// 세션이 알리는 일. 하나의 세션에서는 일어난 순서대로 온다.
pub enum Event {
    /// 접속 완료: 원격의 "사용자@호스트명"
    Connected(String),
    /// 작업 출력 한 줄 (줄바꿈 제외)
    Output(u64, String),
    /// 작업 종료: 종료 코드
    Done(u64, i32),
    /// 시작하기 전에 [`Session::interrupt`] 로 취소된 작업
    Cancelled(u64),
    /// ssh 자체의 메시지 (stderr 한 줄)
    Ssh(String),
    /// 세션 종료. None: [`Session::close`] 로 닫음, Some: 끊긴 이유
    Closed(Option<String>),
}

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

enum Msg {
    Job(u64, Job),
    Line(String),
    Interrupt,
    Eof,
}

/// 실행 중인 SSH 세션. 버리면 닫힌다.
pub struct Session {
    tx: Sender<Msg>,
    child: Arc<Mutex<Child>>,
    closing: Arc<AtomicBool>,
}

impl Session {
    /// ssh 를 띄워 접속을 시작한다. 결과는 emit 으로 온다 (Connected 또는 Closed).
    /// 접속이 끝나기 전에 넣은 작업은 접속 후 차례로 실행된다.
    pub fn connect(target: &Target, emit: Emit) -> Result<Session, String> {
        Session::start(build_ssh_command(target)?, emit)
    }

    /// cmd 는 stdin 으로 셸 명령을 읽는 `sh` 를 실행해야 한다 (ssh 로 원격 `sh`, 시험에서는 로컬 `sh`).
    fn start(mut cmd: Command, emit: Emit) -> Result<Session, String> {
        let mut child =
            cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
                if e.kind() == io::ErrorKind::NotFound {
                    "'ssh' executable not found".to_string()
                } else {
                    format!("cannot start ssh: {e}")
                }
            })?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let stderr = child.stderr.take().expect("stderr is piped");
        let mark = new_mark();
        // 인증이 끝나기 전에 써 두어도 된다: 파이프에 있다가 원격 sh 가 읽는다
        let _ = stdin.write_all(bootstrap(&mark).as_bytes()).and_then(|()| stdin.flush());

        let (tx, rx) = mpsc::channel();
        let child = Arc::new(Mutex::new(child));
        let closing = Arc::new(AtomicBool::new(false));
        {
            let tx = tx.clone();
            thread::spawn(move || {
                for_each_line(stdout, |line| {
                    let _ = tx.send(Msg::Line(line));
                });
                let _ = tx.send(Msg::Eof);
            });
        }
        {
            let emit = emit.clone();
            thread::spawn(move || {
                for_each_line(stderr, |line| {
                    if !line.trim().is_empty() {
                        emit(Event::Ssh(line));
                    }
                })
            });
        }
        {
            let (child, closing) = (child.clone(), closing.clone());
            thread::spawn(move || {
                let error = drive(&rx, stdin, &mark, &emit);
                // stdout 이 닫혔으면 ssh 는 곧 끝난다. 남아 있으면 정리한다.
                let code = wait_or_kill(&child, Duration::from_secs(5));
                let error = (!closing.load(Ordering::SeqCst))
                    .then(|| error.unwrap_or_else(|| format!("SSH session ended (ssh exit code {code})")));
                emit(Event::Closed(error));
            });
        }
        Ok(Session { tx, child, closing })
    }

    /// 작업을 맡긴다. 앞의 작업이 끝나면 차례로 실행된다. 세션이 이미 끝났으면 false.
    pub fn run(&self, id: u64, job: Job) -> bool {
        self.tx.send(Msg::Job(id, job)).is_ok()
    }

    /// 터미널의 Ctrl+C 처럼 실행 중인 작업을 중단시키고, 아직 시작하지 않은 작업은 취소한다
    /// ([`Event::Cancelled`]). 가짜 터미널에서 도는 명령에는 그 터미널에 Ctrl+C 를 입력하고 (전경 작업이
    /// SIGINT 를 받는다), 그 밖에는 작업의 프로세스들에 SIGINT 를 보낸다. 접속은 그대로다.
    /// SIGINT 를 무시하는 프로그램은 멈추지 않는다: 그때는 [`Session::close`] 로 끊는다.
    pub fn interrupt(&self) {
        let _ = self.tx.send(Msg::Interrupt);
    }

    /// ssh 를 끝낸다. 실행 중인 원격 작업은 출력 파이프가 닫히면서 중단된다.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let _ = self.child.lock().unwrap().kill();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.close();
    }
}

/// 요청을 보내고 출력을 나눠 알린다. stdout 이 닫히면 돌아온다.
/// 접속 전에 끝났으면 그때까지의 원격 출력을 담은 오류 문구를 돌려준다.
fn drive(rx: &mpsc::Receiver<Msg>, mut stdin: ChildStdin, mark: &str, emit: &Emit) -> Option<String> {
    let ready = format!("{mark} READY ");
    let done = format!("{mark} DONE ");
    let mut connected = false;
    let mut early: Vec<String> = Vec::new(); // 접속 전 원격 출력 (셸 초기화 스크립트 등)
    let mut queue: VecDeque<(u64, Job)> = VecDeque::new();
    // 실행 중인 작업과, 아직 내보내지 않은 마지막 줄: 표식 앞의 줄바꿈은 우리가 넣은 것이라
    // 표식을 만나면 마지막 줄이 비어 있을 때 버린다
    let mut current: Option<(u64, Option<String>)> = None;

    for msg in rx {
        match msg {
            Msg::Job(id, job) => queue.push_back((id, job)),
            Msg::Interrupt => {
                for (id, _) in queue.drain(..) {
                    emit(Event::Cancelled(id));
                }
                if current.is_some() {
                    send(&mut stdin, "INT\n");
                }
            }
            Msg::Eof => break,
            Msg::Line(line) if !connected => {
                if let Some(who) = line.strip_prefix(&ready) {
                    connected = true;
                    emit(Event::Connected(who.trim().to_string()));
                } else if early.len() < 20 {
                    early.push(line);
                }
            }
            Msg::Line(line) => {
                let Some((id, held)) = current.as_mut() else { continue }; // 작업 사이의 출력은 버린다
                if let Some(code) = line.strip_prefix(&done) {
                    if let Some(last) = held.take().filter(|l| !l.is_empty()) {
                        emit(Event::Output(*id, last));
                    }
                    emit(Event::Done(*id, code.trim().parse().unwrap_or(-1)));
                    // 감시자를 끝낸다: 원격 sh 는 그 뒤에야 다음 요청을 읽는다
                    send(&mut stdin, "END\n");
                    current = None;
                } else if let Some(prev) = held.replace(line) {
                    emit(Event::Output(*id, prev));
                }
            }
        }
        if connected && current.is_none() {
            if let Some((id, job)) = queue.pop_front() {
                send(&mut stdin, &job_request(&job));
                current = Some((id, None));
            }
        }
    }
    (!connected).then(|| {
        let mut msg = "SSH connection failed".to_string();
        for line in early {
            msg.push('\n');
            msg.push_str(&line);
        }
        msg
    })
}

/// 원격 sh 에 쓴다. 쓰기 실패는 곧 Eof 로 이어진다.
fn send(stdin: &mut ChildStdin, s: &str) {
    let _ = stdin.write_all(s.as_bytes()).and_then(|()| stdin.flush());
}

fn for_each_line(reader: impl Read, mut f: impl FnMut(String)) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    while matches!(reader.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
        let line = String::from_utf8_lossy(&buf);
        f(line.trim_end_matches(['\r', '\n']).to_string());
        buf.clear();
    }
}

fn wait_or_kill(child: &Mutex<Child>, limit: Duration) -> String {
    let deadline = Instant::now() + limit;
    loop {
        let mut child = child.lock().unwrap();
        match child.try_wait() {
            Ok(Some(status)) => return status.code().map_or_else(|| "?".into(), |c| c.to_string()),
            Ok(None) if Instant::now() < deadline => {}
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return "?".into();
            }
        }
        drop(child);
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 로컬 `sh` 를 원격 셸 대신 써서 요청/응답 규약을 확인한다.
    fn local_session() -> (Session, mpsc::Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        let emit: Emit = Arc::new(move |ev| {
            let _ = tx.lock().unwrap().send(ev);
        });
        let session = Session::start(Command::new("sh"), emit).expect("this test needs `sh` on PATH");
        (session, rx)
    }

    /// 작업 id 의 (출력 줄, 종료 코드)
    fn collect(rx: &mpsc::Receiver<Event>, id: u64) -> (Vec<String>, i32) {
        let mut lines = Vec::new();
        loop {
            match rx.recv_timeout(Duration::from_secs(20)).expect("session answers") {
                Event::Output(i, l) if i == id => lines.push(l),
                Event::Done(i, code) if i == id => return (lines, code),
                Event::Closed(e) => panic!("session closed: {e:?}"),
                _ => {}
            }
        }
    }

    #[test]
    fn commands_keep_cwd_and_report_output_and_exit_codes() {
        let (session, rx) = local_session();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), Event::Connected(_)));

        session.run(1, Job::Command("cd / && echo one; echo two 1>&2".into()));
        assert_eq!(collect(&rx, 1), (vec!["one".to_string(), "two".to_string()], 0));

        // 줄바꿈 없이 끝나는 출력, 이어지는 작업 디렉터리, 종료 코드
        session.run(2, Job::Command("printf 'no newline'; pwd; exit 3".into()));
        assert_eq!(collect(&rx, 2), (vec!["no newline/".to_string()], 3));

        // 문법 오류는 그 작업만 실패하고 세션은 이어진다
        session.run(3, Job::Command("if then".into()));
        assert_ne!(collect(&rx, 3).1, 0);

        // 출력 없음, stdin 은 /dev/null 이라 기다리지 않는다
        session.run(4, Job::Command("cat".into()));
        assert_eq!(collect(&rx, 4), (vec![], 0));

        // 스크립트: #! 인터프리터, $0, CRLF, 작은따옴표
        let body = "#!/bin/sh -e\r\necho \"name=$0 it's\"\r\nfalse\r\necho unreachable\r\n";
        session.run(5, Job::Script { name: "x.sh".into(), body: body.into() });
        assert_eq!(collect(&rx, 5), (vec!["name=x.sh it's".to_string()], 1));

        // 앞의 작업이 끝나기 전에 맡긴 작업은 차례로 실행된다
        session.run(6, Job::Command("sleep 1; echo first".into()));
        session.run(7, Job::Command("echo second".into()));
        assert_eq!(collect(&rx, 6), (vec!["first".to_string()], 0));
        assert_eq!(collect(&rx, 7), (vec!["second".to_string()], 0));

        session.close();
        loop {
            if let Event::Closed(e) = rx.recv_timeout(Duration::from_secs(20)).unwrap() {
                assert!(e.is_none(), "closing on purpose is not an error: {e:?}");
                break;
            }
        }
    }

    /// 작업 id 가 이 줄을 낼 때까지 (줄은 다음 줄이 와야 나오므로 작업은 한 줄 더 찍어야 한다)
    fn wait_line(rx: &mpsc::Receiver<Event>, id: u64, want: &str) {
        loop {
            match rx.recv_timeout(Duration::from_secs(20)).expect("session answers") {
                Event::Output(i, l) if i == id && l == want => return,
                Event::Done(i, code) if i == id => panic!("job {id} ended ({code}) before printing {want:?}"),
                Event::Closed(e) => panic!("session closed: {e:?}"),
                _ => {}
            }
        }
    }

    #[test]
    fn interrupt_stops_the_running_job_cancels_queued_ones_and_keeps_the_session() {
        let (session, rx) = local_session();

        // 명령: 실행 중인 것은 멈추고 (sleep 30 은 recv 제한 20초보다 길다), 대기 중인 것은 취소된다
        session.run(1, Job::Command("echo start; echo .; sleep 30; echo unreachable".into()));
        wait_line(&rx, 1, "start");
        session.run(2, Job::Command("echo queued".into()));
        session.interrupt();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), Event::Cancelled(2)));
        let (lines, code) = collect(&rx, 1);
        assert_eq!(lines, vec!["."]);
        assert_ne!(code, 0);

        // 스크립트도 멈춘다
        let body = "echo start\necho .\nsleep 30\necho unreachable\n";
        session.run(3, Job::Script { name: "s.sh".into(), body: body.into() });
        wait_line(&rx, 3, "start");
        session.interrupt();
        let (lines, code) = collect(&rx, 3);
        assert_eq!(lines, vec!["."]);
        assert_ne!(code, 0);

        // 세션은 이어진다. 실행 중인 작업이 없을 때의 중단은 아무 일도 하지 않는다.
        session.interrupt();
        session.run(4, Job::Command("echo after".into()));
        assert_eq!(collect(&rx, 4), (vec!["after".to_string()], 0));
    }
}
