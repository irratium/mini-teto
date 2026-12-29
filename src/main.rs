#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod gfx;
mod lines;
mod sound;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod win;
#[cfg(target_os = "linux")]
mod x11;

use app::{now, socket_path};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};

const USAGE: &str = "mini-teto — a desktop pet

  mini-teto                start her (or wave at the one already running)
  mini-teto say <text>     make her say something
  mini-teto sing | feed | eat | poke | menu | home
  mini-teto fling [vx vy]  throw her
  mini-teto hide [minutes] / show
  mini-teto quit";

#[cfg(unix)]
fn send(cmd: &str) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(socket_path())?;
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(1)));
    stream.write_all(cmd.as_bytes())?;
    Ok(())
}

#[cfg(windows)]
fn send(cmd: &str) -> std::io::Result<()> {
    use std::net::TcpStream;
    let mut stream = TcpStream::connect("127.0.0.1:47625")?;
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(1)));
    stream.write_all(cmd.as_bytes())?;
    Ok(())
}

#[cfg(unix)]
fn take_lock() -> Option<fs::File> {
    let sock = socket_path();
    let path = PathBuf::from(format!("{}.lock", sock.display()));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .open(&path)
        .ok()?;
    match rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Some(file),
        Err(_) => None,
    }
}

#[cfg(not(unix))]
fn take_lock() -> Option<fs::File> {
    Some(
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open("mini-teto.lock")
            .ok()?,
    )
}

#[cfg(unix)]
fn serve_commands() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel::<String>();
    let path = socket_path();
    let _ = fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("mini-teto: no command socket ({e}); `mini-teto say …` will not reach her");
            return rx;
        }
    };
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = String::new();
            let mut conn = stream;
            let _ = conn.read_to_string(&mut s);
            let s = s.trim().to_string();
            if !s.is_empty() {
                let _ = tx.send(s);
            }
        }
    });
    rx
}

#[cfg(not(unix))]
fn serve_commands() -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel::<String>();
    use std::net::TcpListener;
    if let Ok(listener) = TcpListener::bind("127.0.0.1:47625") {
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut s = String::new();
                let mut conn = stream;
                let _ = conn.read_to_string(&mut s);
                let s = s.trim().to_string();
                if !s.is_empty() {
                    let _ = tx.send(s);
                }
            }
        });
    }
    rx
}

fn main() -> ExitCode {
    let mut argv: Vec<String> = env::args().skip(1).collect();
    if let Some(first) = argv.first() {
        if first == "-h" || first == "--help" || first == "help" {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
    }
    if !argv.is_empty() {
        if send(&argv.join(" ")).is_ok() {
            return ExitCode::SUCCESS;
        }
        if argv[0] != "start" {
            eprintln!("mini-teto is not running; start it with `mini-teto`");
            return ExitCode::from(1);
        }
        argv.clear();
    } else if send("show").is_ok() {
        let _ = send("poke");
        return ExitCode::SUCCESS;
    }
    let Some(_lock) = take_lock() else {
        return ExitCode::SUCCESS;
    };
    let _ = now();
    let rx = serve_commands();
    let result = run_gui(rx);
    let path = socket_path();
    let _ = fs::remove_file(path);
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

fn run_gui(cmds: mpsc::Receiver<String>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let forced = env::var("MINI_TETO_BACKEND").unwrap_or_default();
        if forced == "layer" {
            return wayland::run_wayland(cmds);
        }
        if forced == "x11" {
            return x11::run_x11(cmds);
        }
        if env::var_os("WAYLAND_DISPLAY").is_some() && wayland::can_use_layer_shell() {
            return wayland::run_wayland(cmds);
        }
        if env::var_os("WAYLAND_DISPLAY").is_some() && env::var_os("DISPLAY").is_none() {
            return Err(
                "mini-teto: this Wayland desktop has neither layer-shell nor XWayland; nothing to draw on"
                    .into(),
            );
        }
        return x11::run_x11(cmds);
    }
    #[cfg(windows)]
    {
        return win::run_win(cmds);
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = cmds;
        Err("mini-teto: this backend is not available".into())
    }
}
