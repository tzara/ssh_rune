//! 헤드리스 미리보기 장면: 창 없이 그려 볼 상태를 만든다 (디버그 빌드에서 `cargo run -- --snap shot.png --scene demo`).

use super::{Conn, Entry, Kind, State, Status};

/// `--scene demo`: 접속된 상태와 실행 결과 몇 개.
pub(super) fn demo(s: &mut State) {
    s.conn = Conn::On("manager@web-01".into());
    s.log = vec!["[*] Connecting to manager@203.0.113.10…".into(), "[*] Connected: manager@web-01".into()];
    let entry = |id, kind, title: &str, lines: &[&str], status| {
        let mut e = Entry::new(id, kind, title.into());
        for l in lines {
            e.append(l);
        }
        e.status = status;
        e
    };
    s.entries = vec![
        // ls --color / grep --color 가 터미널에서 내보내는 그대로
        entry(1, Kind::Command, "$ ls -al", &[
            "total 28",
            "drwx------ 4 manager manager 4096 Dec  7 09:12 \x1b[0m\x1b[01;34m.\x1b[0m",
            "drwxr-xr-x 5 root    root    4096 Nov 30 18:40 \x1b[01;34m..\x1b[0m",
            "-rw-r--r-- 1 manager manager  231 Nov 30 18:40 .bashrc",
            "lrwxrwxrwx 1 manager manager   11 Dec  1 10:02 \x1b[01;36mlogs\x1b[0m -> \x1b[01;34m/var/log\x1b[0m",
            "-rwxr-xr-x 1 manager manager  812 Dec  5 14:20 \x1b[01;32mdeploy.sh\x1b[0m",
            "-rw-r--r-- 1 manager manager 9.1M Dec  6 22:01 \x1b[01;31mbackup.tar.gz\x1b[0m",
            "drwxrwxrwt 2 manager manager 4096 Dec  7 08:55 \x1b[30;42mshared\x1b[0m",
        ], Status::Exit(0)),
        entry(2, Kind::Command, "$ grep -rn ERROR logs/app.log", &[
            "\x1b[35m\x1b[Klogs/app.log\x1b[m\x1b[K\x1b[36m\x1b[K:\x1b[m\x1b[K\x1b[32m\x1b[K42\x1b[m\x1b[K\x1b[36m\x1b[K:\x1b[m\x1b[K2026-12-07 09:10:11 \x1b[01;31m\x1b[KERROR\x1b[m\x1b[K disk full",
        ], Status::Exit(0)),
        entry(3, Kind::Command, "$ cat /nonexistent", &["cat: /nonexistent: No such file or directory"], Status::Exit(1)),
        entry(4, Kind::Script, "System info (sysinfo.sh)", &["== host", "web-01", "== os", "Ubuntu 24.04.1 LTS"], Status::Running),
    ];
    s.next_id = 5;
    s.active = vec![4];
}

/// `--scene hosts`: 호스트 선택 상자를 연 상태.
pub(super) fn hosts(s: &mut State) {
    s.open = Some("host");
}

/// `--scene scripts`: 스크립트 선택 상자를 연 상태.
pub(super) fn scripts(s: &mut State) {
    s.open = Some("script");
}
