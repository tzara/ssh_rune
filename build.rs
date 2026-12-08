//! Windows: assets/icon.ico 를 실행 파일의 아이콘 리소스(ID 1)로 넣는다.
//! 탐색기·바로 가기에 보이는 아이콘이고, main 이 같은 리소스를 창과 작업 표시줄 아이콘으로 쓴다.

const ICON: &str = "assets/icon.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON}");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id(ICON, "1");
        res.compile().expect("embedding the icon resource");
    }
}
