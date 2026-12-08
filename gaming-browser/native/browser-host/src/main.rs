fn main() {
    println!("Andromeda Browser native host");
    println!("Build channel: development");
    println!("Browser engine: not integrated yet");

    if std::env::args().any(|argument| argument == "--version") {
        println!("Version: {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    eprintln!(
        "The native shell is not a usable browser yet: the pinned CEF runtime,          process bootstrap, and rendering integration must be installed before launch."
    );
    std::process::exit(2);
}
