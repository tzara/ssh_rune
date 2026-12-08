//! 원격 `sh` 와의 규약: 세션을 열 때 한 번 보내는 준비(`bootstrap`)와 작업마다 보내는 요청(`job_request`).

use super::Job;

/// 가짜 터미널의 크기: 터미널 폭에 맞춰 자르는 명령(`ps aux` 등)이 넉넉히 보이게
const PTY_COLUMNS: u32 = 200;
const PTY_ROWS: u32 = 50;

/// 세션마다 다른 표식: 원격 출력이 우연히 표식과 같아지지 않게 한다.
pub(super) fn new_mark() -> String {
    let mut buf = [0u8; 12];
    getrandom::fill(&mut buf).expect("OS random source unavailable");
    let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    format!("SSHRUNE_{hex}")
}

/// POSIX 셸 단일 인용
pub(super) fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r#"'"'"'"#))
}

/// 원격 sh 가 처음 읽는 부분: 상태 변수를 만들고, 가짜 터미널을 쓸 수 있는지 보고, 접속 완료를 알린다.
///
/// `script` 의 입력은 읽기·쓰기로 연 FIFO(`<>`)다: 데이터도 EOF 도 오지 않는다. util-linux 2.23(CentOS 7)의
/// script 는 입력이 EOF 면 명령을 기다리지 않고 바로 끝나 (종료 코드 0) 출력이 표식 뒤에 와 버려진다.
pub(super) fn bootstrap(mark: &str) -> String {
    format!(
        "__M='{mark}'\n\
         __CWDF=$(mktemp 2>/dev/null) || __CWDF=/tmp/ssh_rune.$$\n\
         export __CWDF\n\
         __FIFO=\"$__CWDF.in\"\n\
         __cwd=$HOME\n\
         trap 'rm -f \"$__CWDF\" \"$__FIFO\"' EXIT\n\
         __pty=\n\
         if [ \"$(uname -s 2>/dev/null)\" = Linux ] && command -v script >/dev/null 2>&1 && command -v bash >/dev/null 2>&1 && \
         command -v timeout >/dev/null 2>&1 && mkfifo \"$__FIFO\" 2>/dev/null && \
         SHELL=/bin/sh timeout 5 script -qec true /dev/null <>\"$__FIFO\" >/dev/null 2>&1; then __pty=1; fi\n\
         {WATCH}\
         printf '%s READY %s@%s\\n' \"$__M\" \"$(id -un 2>/dev/null || whoami)\" \"$(hostname 2>/dev/null || uname -n)\"\n"
    )
}

/// 작업마다 뒤에서 띄우는 감시자 (`__watch <가짜 터미널이면 1>`). fd 3 은 원격 sh 의 stdin 이다
/// (뒤에서 띄운 명령의 stdin 은 /dev/null 이 되므로 따로 둔다). `read` 는 파이프에서 한 바이트씩 읽어
/// 자기 줄만 가져간다. `INT` 를 받으면
/// - 가짜 터미널: script 의 입력 FIFO 에 Ctrl+C(\003)를 쓴다. 터미널이 전경 작업에 SIGINT 를 보낸다.
///   읽기·쓰기로 열어 script 가 없어도 막히지 않는다 (아무도 열지 않은 FIFO 의 글자는 버려진다).
/// - 그 밖: 원격 sh(`$$`)의 자손 프로세스에 SIGINT 를 보낸다. 감시자 자신(과 그 자식 ps, awk)은 뺀다.
///   `ps -ef` 의 둘째·셋째 칸(PID, PPID)은 Linux, BSD, macOS 에서 같다.
const WATCH: &str = r#"exec 3<&0
__watch() {
  __w=$(exec sh -c 'echo $PPID')
  while IFS= read -r __c <&3 && [ "$__c" = INT ]; do
    if [ -n "$1" ]; then printf '\003' 1<>"$__FIFO"
    else kill -INT $(ps -ef 2>/dev/null | awk -v r="$$" -v w="$__w" '
      $2 ~ /^[0-9]+$/ { k[$3] = k[$3] " " $2 }
      END { n = split(k[r], q, " ")
        for (i = 1; i <= n; i++) { if (q[i] == w) continue; printf "%s ", q[i]
          m = split(k[q[i]], c, " "); for (j = 1; j <= m; j++) q[++n] = c[j] } }') 2>/dev/null
    fi
  done
}
"#;

/// 작업 하나의 요청. 감시자를 띄우고 자식 셸에서 실행하고 표식 줄로 끝을 알린 뒤, 감시자가 `END` 를 받고
/// 끝나기를 기다린다. 작업에는 fd 3 을 넘기지 않는다.
pub(super) fn job_request(job: &Job) -> String {
    let (run, tty) = match job {
        Job::Command(cmd) => {
            // 끝난 뒤의 작업 디렉터리를 남겨 다음 요청이 이어받게 한다 (`exit` 로 끝나면 그대로)
            let save_cwd = "__r=$?; pwd >\"$__CWDF\" 2>/dev/null";
            let plain = format!("{cmd}\n{save_cwd}; exit $__r");
            // 가짜 터미널: script 가 터미널을 만들고 그 안에서 .bashrc 를 읽은 대화형 bash 가 실행한다.
            // 터미널 폭을 정하고 (stty 는 입력인 터미널에 쓴다), 명령의 입력은 /dev/null 로 (cat 등이 기다리지 않게),
            // 기록 파일을 남기지 않고, ! 기록 확장을 끄고, 페이저(less)가 기다리지 않게 한다.
            // 대화형 bash 는 exit 때 "exit" 를 찍으므로 종료 코드는 하위 셸 `(exit N)` 으로 남긴다.
            // script -e: 명령의 종료 코드를 돌려준다. 입력 FIFO 는 bootstrap 참고.
            let tty = format!(
                "stty cols {PTY_COLUMNS} rows {PTY_ROWS} 2>/dev/null; exec </dev/null; unset HISTFILE; set +H; \
                 export PAGER=cat GIT_PAGER=cat SYSTEMD_PAGER=cat MANPAGER=cat\n{cmd}\n{save_cwd}; (exit $__r)"
            );
            let tty = format!("exec bash -ic {} ssh_rune", sh_quote(&tty));
            let run = format!(
                "if [ -n \"$__pty\" ]; then TERM=xterm-256color SHELL=/bin/sh script -qec {} /dev/null <>\"$__FIFO\"; \
                 else sh -c {} ssh_rune; fi",
                sh_quote(&tty),
                sh_quote(&plain)
            );
            (run, "\"$__pty\"")
        }
        Job::Script { name, body } => {
            // CRLF 로 저장된 스크립트도 원격 셸이 해석할 수 있게 \r 제거
            let body = body.replace('\r', "");
            let interp = body
                .strip_prefix("#!")
                .and_then(|rest| rest.lines().next())
                .map(|l| l.split_whitespace().map(sh_quote).collect::<Vec<_>>().join(" "))
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| "sh".into());
            (format!("{interp} -c {} {}", sh_quote(&body), sh_quote(name)), "''")
        }
    };
    format!(
        "cd \"$__cwd\" 2>/dev/null; __watch {tty} & __w=$!; {run} </dev/null 3<&- 2>&1; __r=$?; \
         if [ -s \"$__CWDF\" ]; then __cwd=$(cat \"$__CWDF\"); : >\"$__CWDF\"; fi; \
         printf '\\n%s DONE %s\\n' \"$__M\" \"$__r\"; wait $__w\n"
    )
}
