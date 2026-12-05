//! Window manager detection, chosen by `XDG_SESSION_TYPE`: a Wayland session
//! asks the kernel which process serves the compositor's socket, an X11
//! session asks the X server through `xprop` (or `wmctrl`), and any other
//! session reports nothing.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use tracing::debug_span;

use super::traits::ReadoutError;

pub(super) fn window_manager() -> Result<String, ReadoutError> {
    let session = std::env::var_os("XDG_SESSION_TYPE");
    match session.as_deref() {
        Some(s) if is_wayland_session(s) => {
            let _span = debug_span!("wm_wayland").entered();
            let socket = wayland_socket_path(
                std::env::var_os("XDG_RUNTIME_DIR").as_deref(),
                std::env::var_os("WAYLAND_DISPLAY").as_deref(),
            )
            .ok_or(ReadoutError::MetricNotAvailable)?;
            wayland_compositor_name(&socket, Path::new("/proc"))
        }
        Some(s) if is_x11_session(s) => {
            let _span = debug_span!("wm_x11").entered();
            xorg_window_manager()
        }
        _ => Err(ReadoutError::MetricNotAvailable),
    }
}

/// Whether `XDG_SESSION_TYPE` names a Wayland session. libmacchina upper-cases
/// only the first letter before comparing with "Wayland", so this accepts the
/// same two spellings and nothing wider.
fn is_wayland_session(session_type: &OsStr) -> bool {
    session_type == "wayland" || session_type == "Wayland"
}

/// Whether `XDG_SESSION_TYPE` names an X11 session, by the same rule as
/// [`is_wayland_session`].
fn is_x11_session(session_type: &OsStr) -> bool {
    session_type == "x11" || session_type == "X11"
}

/// Resolve the compositor's socket the way libwayland's
/// `wl_display_connect(NULL)` does: `WAYLAND_DISPLAY` (default `wayland-0`),
/// used as is when absolute, otherwise joined onto `XDG_RUNTIME_DIR`.
fn wayland_socket_path(runtime_dir: Option<&OsStr>, display: Option<&OsStr>) -> Option<PathBuf> {
    let display = Path::new(
        display
            .filter(|d| !d.is_empty())
            .unwrap_or("wayland-0".as_ref()),
    );
    if display.is_absolute() {
        return Some(display.to_path_buf());
    }
    let runtime_dir = runtime_dir.filter(|d| !d.is_empty())?;
    Some(Path::new(runtime_dir).join(display))
}

/// Name the process serving the Wayland socket at `socket`: connect to it,
/// read the peer's PID from the kernel (`SO_PEERCRED`), and read
/// `<proc_root>/<pid>/comm`. Nothing is sent over the socket, so no Wayland
/// protocol is spoken and no client library is loaded.
fn wayland_compositor_name(socket: &Path, proc_root: &Path) -> Result<String, ReadoutError> {
    let stream = std::os::unix::net::UnixStream::connect(socket)
        .map_err(|_| ReadoutError::MetricNotAvailable)?;
    let pid = peer_pid(&stream).ok_or(ReadoutError::MetricNotAvailable)?;
    let comm = std::fs::read_to_string(proc_root.join(pid.to_string()).join("comm"))
        .map_err(|_| ReadoutError::MetricNotAvailable)?;
    let name = comm.strip_suffix('\n').unwrap_or(&comm);
    if name.is_empty() {
        return Err(ReadoutError::MetricNotAvailable);
    }
    Ok(name.to_string())
}

/// The PID of the process at the other end of a connected Unix socket, or
/// `None` when the kernel cannot report it. The kernel reports 0 when that
/// process lives outside the caller's PID namespace (e.g. inside a container
/// that mounts the host's Wayland socket), and its PID would name a different
/// process in this namespace's `/proc`, so 0 is treated as unknown.
fn peer_pid(stream: &std::os::unix::net::UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;

    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the descriptor is open for the borrow of `stream`, and `cred`
    // and `len` are valid for writes of the `ucred` size passed in `len`.
    // `ucred` holds plain integers, so any bytes the kernel writes are a
    // valid value.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    if rc != 0 || len as usize != std::mem::size_of::<libc::ucred>() {
        return None;
    }
    u32::try_from(cred.pid).ok().filter(|&pid| pid != 0)
}

/// Ask the X server for the EWMH window manager's name: the
/// `_NET_SUPPORTING_WM_CHECK` window's `_NET_WM_NAME`, through `xprop`, then
/// the first line of `wmctrl -m`.
fn xorg_window_manager() -> Result<String, ReadoutError> {
    let from_xprop =
        run("xprop", &["-root", "-notype", "_NET_SUPPORTING_WM_CHECK"]).and_then(|root| {
            let id = supporting_wm_window(&root)?;
            let props = run(
                "xprop",
                &[
                    "-id",
                    id,
                    "-notype",
                    "-len",
                    "25",
                    "-f",
                    "_NET_WM_NAME",
                    "8t",
                ],
            )?;
            parse_xprop_wm_name(&props)
        });
    if let Some(name) = from_xprop {
        return Ok(name);
    }
    let wmctrl = run("wmctrl", &["-m"]).ok_or_else(|| {
        ReadoutError::Other("xprop or wmctrl is needed to name the X11 window manager".into())
    })?;
    parse_wmctrl_name(&wmctrl).ok_or_else(|| {
        ReadoutError::Other(
            "Window manager not available — perhaps it's not EWMH-compliant.".to_string(),
        )
    })
}

/// Stdout of `program` run with fixed `args`, or `None` when it is missing
/// or not valid UTF-8.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let _span = debug_span!("subprocess", cmd = %program).entered();
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()
}

/// The window id ending `_NET_SUPPORTING_WM_CHECK: window id # 0x600008`.
fn supporting_wm_window(xprop_root: &str) -> Option<&str> {
    xprop_root
        .trim_end()
        .rsplit(' ')
        .next()
        .filter(|id| !id.is_empty())
}

/// The value of `_NET_WM_NAME = "name"`, unquoted.
fn parse_xprop_wm_name(xprop: &str) -> Option<String> {
    let line = xprop.lines().find(|l| l.starts_with("_NET_WM_NAME"))?;
    let (_, value) = line.split_once('=')?;
    Some(value.trim().replace(['"', '\''], ""))
}

/// The name from the first line of `wmctrl -m` (`Name: Openbox`), unless it
/// is empty or `N/A`.
fn parse_wmctrl_name(wmctrl: &str) -> Option<String> {
    let first = wmctrl.lines().next()?;
    let name = first.replace("Name:", "").trim().to_string();
    (!name.is_empty() && name != "N/A").then_some(name)
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::OsStr,
        fs,
        os::unix::net::{UnixListener, UnixStream},
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::{
        is_wayland_session, is_x11_session, parse_wmctrl_name, parse_xprop_wm_name, peer_pid,
        supporting_wm_window, wayland_compositor_name, wayland_socket_path,
    };

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    /// The longest path a Unix socket can be bound to: `sun_path` is 108
    /// bytes on Linux, one of which is the terminating NUL.
    const MAX_SOCKET_PATH: usize = 107;

    /// The socket name every test binds inside its tree.
    const SOCKET_NAME: &str = "wayland-0";

    /// A temporary directory standing in for both `XDG_RUNTIME_DIR` (it
    /// holds the fake compositor's socket) and `/proc`.
    struct TempTree(PathBuf);

    impl TempTree {
        fn new() -> Self {
            let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let name = format!("purrfetch-wl-test-{}-{id}", std::process::id());
            let path = socket_parent(&std::env::temp_dir(), &name);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn socket(&self) -> PathBuf {
            self.0.join(SOCKET_NAME)
        }

        /// Write `<root>/proc/<this test process's pid>/comm`: the fake
        /// compositor's listener lives in this process, so the kernel
        /// reports this PID as the socket's peer.
        fn fake_proc(&self, comm: &str) -> PathBuf {
            let proc_root = self.0.join("proc");
            let dir = proc_root.join(std::process::id().to_string());
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("comm"), comm).unwrap();
            proc_root
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// `<temp_dir>/<name>`, unless a socket inside it would exceed
    /// `MAX_SOCKET_PATH` (a long `TMPDIR`), in which case `/tmp/<name>`.
    fn socket_parent(temp_dir: &Path, name: &str) -> PathBuf {
        let preferred = temp_dir.join(name);
        if preferred.join(SOCKET_NAME).as_os_str().len() <= MAX_SOCKET_PATH {
            preferred
        } else {
            Path::new("/tmp").join(name)
        }
    }

    #[test]
    fn socket_parent_avoids_overlong_socket_paths() {
        let name = "purrfetch-wl-test-1-0";
        assert_eq!(
            socket_parent(Path::new("/var/tmp"), name),
            PathBuf::from("/var/tmp/purrfetch-wl-test-1-0")
        );
        let long = PathBuf::from(format!("/{}", "t".repeat(100)));
        let parent = socket_parent(&long, name);
        assert_eq!(parent, PathBuf::from("/tmp/purrfetch-wl-test-1-0"));
        assert!(parent.join(SOCKET_NAME).as_os_str().len() <= MAX_SOCKET_PATH);
    }

    #[test]
    fn wayland_gate_matches_libmacchina_spellings() {
        assert!(is_wayland_session(OsStr::new("wayland")));
        assert!(is_wayland_session(OsStr::new("Wayland")));
        assert!(!is_wayland_session(OsStr::new("WAYLAND")));
        assert!(!is_wayland_session(OsStr::new("x11")));
        assert!(!is_wayland_session(OsStr::new("tty")));
        assert!(!is_wayland_session(OsStr::new("")));
    }

    #[test]
    fn x11_gate_matches_libmacchina_spellings() {
        assert!(is_x11_session(OsStr::new("x11")));
        assert!(is_x11_session(OsStr::new("X11")));
        assert!(!is_x11_session(OsStr::new("wayland")));
        assert!(!is_x11_session(OsStr::new("tty")));
        assert!(!is_x11_session(OsStr::new("")));
    }

    #[test]
    fn socket_path_follows_libwayland_rules() {
        let run = Some(OsStr::new("/run/user/1000"));
        assert_eq!(
            wayland_socket_path(run, Some(OsStr::new("wayland-1"))),
            Some(PathBuf::from("/run/user/1000/wayland-1"))
        );
        // Unset or empty WAYLAND_DISPLAY defaults to wayland-0.
        assert_eq!(
            wayland_socket_path(run, None),
            Some(PathBuf::from("/run/user/1000/wayland-0"))
        );
        assert_eq!(
            wayland_socket_path(run, Some(OsStr::new(""))),
            Some(PathBuf::from("/run/user/1000/wayland-0"))
        );
        // An absolute WAYLAND_DISPLAY is used as is, runtime dir or not.
        assert_eq!(
            wayland_socket_path(None, Some(OsStr::new("/tmp/wl.sock"))),
            Some(PathBuf::from("/tmp/wl.sock"))
        );
        // A relative name needs XDG_RUNTIME_DIR.
        assert_eq!(
            wayland_socket_path(None, Some(OsStr::new("wayland-0"))),
            None
        );
        assert_eq!(wayland_socket_path(Some(OsStr::new("")), None), None);
    }

    #[test]
    fn names_the_process_serving_the_socket() {
        let tree = TempTree::new();
        let socket = tree.socket();
        let _listener = UnixListener::bind(&socket).unwrap();
        let proc_root = tree.fake_proc("sway\n");
        assert_eq!(
            wayland_compositor_name(&socket, &proc_root).unwrap(),
            "sway"
        );
    }

    #[test]
    fn peer_pid_is_the_listening_process() {
        let tree = TempTree::new();
        let socket = tree.socket();
        let _listener = UnixListener::bind(&socket).unwrap();
        let stream = UnixStream::connect(&socket).unwrap();
        assert_eq!(peer_pid(&stream), Some(std::process::id()));
    }

    #[test]
    fn fails_without_a_listening_socket() {
        let tree = TempTree::new();
        let proc_root = tree.fake_proc("sway\n");
        assert!(wayland_compositor_name(&tree.socket(), &proc_root).is_err());
    }

    #[test]
    fn fails_when_the_peer_has_no_readable_comm() {
        let tree = TempTree::new();
        let socket = tree.socket();
        let _listener = UnixListener::bind(&socket).unwrap();
        assert!(wayland_compositor_name(&socket, &tree.0.join("proc")).is_err());
        let proc_root = tree.fake_proc("\n");
        assert!(wayland_compositor_name(&socket, &proc_root).is_err());
    }

    #[test]
    fn real_proc_names_this_process() {
        let tree = TempTree::new();
        let socket = tree.socket();
        let _listener = UnixListener::bind(&socket).unwrap();
        let expected = fs::read_to_string("/proc/self/comm").unwrap();
        assert_eq!(
            wayland_compositor_name(&socket, Path::new("/proc")).unwrap(),
            expected.trim_end_matches('\n')
        );
    }

    #[test]
    fn parses_xprop_output() {
        assert_eq!(
            supporting_wm_window("_NET_SUPPORTING_WM_CHECK: window id # 0x600008\n"),
            Some("0x600008")
        );
        assert_eq!(supporting_wm_window("\n"), None);
        assert_eq!(
            parse_xprop_wm_name("WM_CLASS = \"x\"\n_NET_WM_NAME = \"Openbox\"\n").as_deref(),
            Some("Openbox")
        );
        assert_eq!(parse_xprop_wm_name("_NET_WM_NAME:  not found.\n"), None);
    }

    #[test]
    fn parses_wmctrl_output() {
        assert_eq!(
            parse_wmctrl_name("Name: i3\nClass: N/A\n").as_deref(),
            Some("i3")
        );
        assert_eq!(parse_wmctrl_name("Name: N/A\n"), None);
        assert_eq!(parse_wmctrl_name(""), None);
    }
}
