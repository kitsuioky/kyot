use std::{
    ffi::CString,
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    fs::File,
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd, RawFd},
};

/// Linux PTYs often return only ~4 KiB per read, regardless of buffer size.
/// Batch already-ready output into one queue entry without waiting for more.
pub fn read_batch(reader: &mut File) -> io::Result<Vec<u8>> {
    let mut batch = vec![0; 64 * 1024];
    let mut used = loop {
        match reader.read(&mut batch) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => break result?,
        }
    };
    while used > 0 && used < batch.len() {
        let mut fd = libc::pollfd { fd: reader.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ready = unsafe { libc::poll(&mut fd, 1, 0) };
        if ready <= 0 || fd.revents & libc::POLLIN == 0 { break; }
        match reader.read(&mut batch[used..]) {
            Ok(0) => break,
            Ok(n) => used += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => break, // Deliver the bytes read before an EOF/error.
        }
    }
    batch.truncate(used);
    Ok(batch)
}

pub struct Pty {
    master: RawFd,
    pid: libc::pid_t,
}

impl Pty {
    pub fn spawn(argv: &[String], cols: u16, rows: u16, cwd: Option<PathBuf>) -> io::Result<Pty> {
        // A terminal Flatpak intentionally starts the host shell. The D-Bus
        // permission for flatpak-spawn is documented in the manifest.
        let host_argv;
        let argv = if std::env::var_os("FLATPAK_ID").is_some() {
            host_argv = [
                "flatpak-spawn", "--host", "--watch-bus",
                "--env=TERM=xterm-256color", "--env=COLORTERM=truecolor",
                "--env=TERM_PROGRAM=Kyot",
            ].into_iter().map(String::from).chain(argv.iter().cloned()).collect::<Vec<_>>();
            &host_argv
        } else { argv };
        let ccwd: Option<CString> = cwd.and_then(|p| CString::new(p.as_os_str().as_bytes()).ok());
        let cargs: Vec<CString> = argv
            .iter()
            .map(|a| CString::new(a.as_str()).unwrap_or_default())
            .collect();
        if cargs.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "comando vazio"));
        }
        let mut ptrs: Vec<*const libc::c_char> = cargs.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let env: Vec<(CString, CString)> = [
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "Kyot"),
        ]
        .iter()
        .map(|(k, v)| (CString::new(*k).unwrap(), CString::new(*v).unwrap()))
        .collect();

        unsafe {
            let mut master: libc::c_int = 0;
            let mut slave: libc::c_int = 0;
            let ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
            if libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &ws as *const _ as *mut _) != 0 {
                return Err(io::Error::last_os_error());
            }
            let mut tio: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(slave, &mut tio) == 0 {
                tio.c_iflag |= libc::IUTF8;
                libc::tcsetattr(slave, libc::TCSANOW, &tio);
            }
            libc::fcntl(master, libc::F_SETFD, libc::FD_CLOEXEC);

            let pid = libc::fork();
            if pid < 0 {
                let error = io::Error::last_os_error();
                libc::close(master);
                libc::close(slave);
                return Err(error);
            }
            if pid == 0 {
                libc::setsid();
                libc::ioctl(slave, libc::TIOCSCTTY as _, 0);
                libc::dup2(slave, 0);
                libc::dup2(slave, 1);
                libc::dup2(slave, 2);
                // Close ALL inherited GPU/desktop descriptors in one syscall.
                // On older kernels, retain the previous portable fallback.
                if libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, 0u32) != 0 {
                    for fd in 3..1024 { libc::close(fd); }
                }
                libc::signal(libc::SIGPIPE, libc::SIG_DFL);
                if let Some(c) = &ccwd {
                    libc::chdir(c.as_ptr());
                }
                for (k, v) in &env {
                    libc::setenv(k.as_ptr(), v.as_ptr(), 1);
                }
                libc::execvp(ptrs[0], ptrs.as_ptr());
                libc::_exit(127);
            }
            libc::close(slave);
            Ok(Pty { master, pid })
        }
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
    }

    pub fn resize(&self, cols: u16, rows: u16, px_w: u16, px_h: u16) {
        let ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: px_w, ws_ypixel: px_h };
        unsafe {
            libc::ioctl(self.master, libc::TIOCSWINSZ as _, &ws);
        }
    }

    fn dup(&self) -> io::Result<File> {
        let fd = unsafe { libc::dup(self.master) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { File::from_raw_fd(fd) })
    }
    pub fn reader(&self) -> io::Result<File> {
        self.dup()
    }
    pub fn writer(&self) -> io::Result<Box<dyn io::Write + Send>> {
        self.dup().map(|file| Box::new(file) as Box<dyn io::Write + Send>)
    }
}

#[cfg(test)]
mod batch_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn batches_bursts_in_order_without_waiting_for_a_full_buffer() {
        use std::os::unix::net::UnixStream;
        use std::os::fd::IntoRawFd;
        let (a, mut b) = UnixStream::pair().unwrap();
        let mut reader = unsafe { File::from_raw_fd(a.into_raw_fd()) };
        let bytes = vec![b'x'; 128 * 1024 + 19];
        let expected = bytes.clone();
        let writer = std::thread::spawn(move || b.write_all(&bytes).unwrap());
        let mut received = vec![];
        loop {
            let part = read_batch(&mut reader).unwrap();
            if part.is_empty() { break; }
            assert!(part.len() <= 64 * 1024);
            received.extend(part);
        }
        writer.join().unwrap();
        assert_eq!(received, expected);
    }

    #[test]
    fn a_short_prompt_is_returned_while_writer_is_still_open() {
        use std::os::unix::net::UnixStream;
        use std::os::fd::IntoRawFd;
        let (a, mut b) = UnixStream::pair().unwrap();
        let mut reader = unsafe { File::from_raw_fd(a.into_raw_fd()) };
        b.write_all(b"$ ").unwrap();
        assert_eq!(read_batch(&mut reader).unwrap(), b"$ ");
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        unsafe {
            libc::kill(self.pid, libc::SIGHUP);
            libc::close(self.master);
            libc::waitpid(self.pid, std::ptr::null_mut(), libc::WNOHANG);
        }
    }
}
