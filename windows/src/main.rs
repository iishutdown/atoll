// Atoll for Windows: the island near the top of the screen. See README-windows.md.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))] // the menu and the commands are used by the window only
mod canvas;
mod font;
mod island;
mod js;
mod magnet;
mod paths;
mod preview;
#[cfg(windows)]
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--preview") {
        return preview::run(&args[1..]);
    }
    #[cfg(windows)]
    win::run(&args);
    #[cfg(not(windows))]
    eprintln!("This is the Windows island. On Linux, use the GNOME extension; here only --preview OUT_DIR works.");
}
