//! SSH 인증: 비밀번호를 입력하면 ssh 가 이 실행 파일을 SSH_ASKPASS 로 다시 띄워 묻고
//! (`ssh::serve_askpass` 가 답한다), 비워 두면 키 / ssh-agent 인증만 시도한다 (BatchMode).
//!
//! 창 없이 그려 보기 (디버그 빌드): `cargo run -- --snap shot.png --scene demo`

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ansi;
mod app;
mod config;
mod ssh;

fn main() {
    // ssh 가 비밀번호를 물으려고 이 실행 파일을 SSH_ASKPASS 로 띄운 경우: 답만 하고 끝낸다
    if ssh::serve_askpass() {
        return;
    }
    // 창 제목 표시줄·작업 표시줄·Alt+Tab 아이콘: build.rs 가 넣은 실행 파일 아이콘(리소스 ID 1)
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    app::run();
}
