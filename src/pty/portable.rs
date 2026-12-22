use std::{io::{self, Read, Write}, path::PathBuf};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

fn error(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

pub struct Pty {
    master: Option<Box<dyn MasterPty + Send>>,
    child: Box<dyn Child + Send + Sync>,
    initial_cwd: Option<PathBuf>,
}

impl Pty {
    pub fn spawn(argv: &[String], cols: u16, rows: u16, cwd: Option<PathBuf>) -> io::Result<Self> {
        let program = argv.first().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "empty command"))?;
        let pair = native_pty_system().openpty(PtySize {
            rows, cols, pixel_width: 0, pixel_height: 0,
        }).map_err(error)?;
        let mut cmd = CommandBuilder::new(program);
        cmd.args(&argv[1..]);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "Kyot");
        if let Some(path) = &cwd { cmd.cwd(path); }
        let child = pair.slave.spawn_command(cmd).map_err(error)?;
        drop(pair.slave);
        Ok(Self { master: Some(pair.master), child, initial_cwd: cwd })
    }

    pub fn reader(&self) -> io::Result<Box<dyn Read + Send>> {
        self.master.as_ref().unwrap().try_clone_reader().map_err(error)
    }

    pub fn writer(&self) -> io::Result<Box<dyn Write + Send>> {
        self.master.as_ref().unwrap().take_writer().map_err(error)
    }

    pub fn cwd(&self) -> Option<PathBuf> {
        // /proc is Linux-only. Preserve the initial folder without inventing a
        // current process directory on systems without a supported query API.
        self.initial_cwd.clone()
    }

    pub fn resize(&self, cols: u16, rows: u16, px_w: u16, px_h: u16) {
        let _ = self.master.as_ref().unwrap().resize(PtySize {
            rows, cols, pixel_width: px_w, pixel_height: px_h,
        });
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let trace = |message| {
            if std::env::var_os("KYOT_TRACE_NATIVE").is_some() {
                eprintln!("kyot pty: {message}");
            }
        };
        // ClosePseudoConsole synchronously flushes its final output. Keep a
        // drain active independently of the UI queue, even after its receiver
        // is gone. Closing without draining can deadlock on Windows.
        #[cfg(target_os = "windows")]
        let drain = self.master.as_ref().and_then(|master| master.try_clone_reader().ok())
            .map(|mut reader| std::thread::spawn(move || {
                let _ = io::copy(&mut reader, &mut io::sink());
            }));
        trace("terminate child");
        let _ = self.child.kill();
        trace("wait for child");
        let _ = self.child.wait();
        trace("close PTY master");
        drop(self.master.take());
        trace("PTY master closed");
        #[cfg(target_os = "windows")]
        if let Some(drain) = drain { let _ = drain.join(); }
        trace("PTY closed");
    }
}

pub fn read_batch(reader: &mut Box<dyn Read + Send>) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; 64 * 1024];
    loop {
        match reader.read(&mut bytes) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => { bytes.truncate(result?); return Ok(bytes); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_shell_runs_inside_a_pty_and_exits() {
        #[cfg(target_os = "windows")]
        let argv = vec!["cmd.exe".into(), "/C".into(), "echo KYOT_PTY_OK".into()];
        #[cfg(not(target_os = "windows"))]
        let argv = vec!["/bin/sh".into(), "-c".into(), "printf KYOT_PTY_OK".into()];
        let pty = Pty::spawn(&argv, 80, 24, None).unwrap();
        pty.resize(100, 30, 800, 480);
        let mut reader = pty.reader().unwrap();
        let mut writer = pty.writer().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(n) = reader.read(&mut buffer) {
                if n == 0 { break; }
                if tx.send(buffer[..n].to_vec()).is_err() { break; }
            }
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut bytes = Vec::new();
        let mut consumed = 0;
        loop {
            let chunk = rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                .unwrap_or_else(|e| panic!("PTY did not produce shell marker: {e}; received {bytes:?}"));
            bytes.extend_from_slice(&chunk);
            // ConPTY's INHERIT_CURSOR flag performs a startup DSR handshake.
            // A real terminal (Term's CSI n handler) replies; this transport
            // test must do the same, including queries split between reads.
            while consumed + 4 <= bytes.len() {
                if &bytes[consumed..consumed + 4] == b"\x1b[6n" {
                    writer.write_all(b"\x1b[1;1R").unwrap();
                    writer.flush().unwrap();
                }
                consumed += 1;
            }
            if bytes.windows(11).any(|w| w == b"KYOT_PTY_OK") { break; }
        }
        drop(pty);
    }
}
