//! An attempt's private folder, and the owner-only socket its commands come in on.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ring::rand::{SecureRandom, SystemRandom};

use super::commands::{Reply, Work};
use crate::tool::{Answer, Ask, COMMAND, SOCKET, TOKEN};

/// The longest path macOS takes for a socket, less some room.
const SOCKET_PATH: usize = 100;

fn random() -> io::Result<String> {
    let mut bytes = [0; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| io::Error::other("no random numbers"))?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

/// A folder only the user can open, removed when this is dropped.
pub(super) struct Folder(PathBuf);

impl Folder {
    pub fn new() -> io::Result<Self> {
        let name = format!("talaria-apply-{}", &random()?[..10]);
        let mut base = std::env::temp_dir();
        if base.join(&name).join("s").as_os_str().len() > SOCKET_PATH {
            base = "/tmp".into();
        }
        let path = base.join(name);
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `text` as one word of a shell script.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// Serves one attempt's commands until [`Server::finish`].
pub(super) struct Server {
    done: Arc<AtomicBool>,
    thread: JoinHandle<Work>,
}

fn answer(mut stream: UnixStream, token: &str, work: &mut Work) -> io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut asked = String::new();
    (&mut stream).take(1024 * 1024).read_to_string(&mut asked)?;
    let reply = match serde_json::from_str::<Ask>(&asked) {
        Ok(ask) if ask.token == token => work.handle(&ask.args, &ask.input),
        _ => Reply {
            ok: false,
            text: "That was not understood.".into(),
        },
    };
    let answer = Answer {
        ok: reply.ok,
        text: reply.text,
    };
    stream.write_all(&serde_json::to_vec(&answer)?)
}

impl Server {
    /// Writes `talaria-apply` into the work's folder and starts listening. `program` is the one
    /// that answers to `talaria-apply`.
    pub fn start(mut work: Work, program: &Path) -> io::Result<Self> {
        let socket = work.folder.join("s");
        let listener = UnixListener::bind(&socket)?;
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let token = random()?;
        let script = format!(
            "#!/bin/sh\n{SOCKET}={} {TOKEN}={} exec {} {COMMAND} \"$@\"\n",
            quoted(&socket.to_string_lossy()),
            quoted(&token),
            quoted(&program.to_string_lossy()),
        );
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(work.folder.join(COMMAND))?
            .write_all(script.as_bytes())?;
        let done = Arc::new(AtomicBool::new(false));
        let over = done.clone();
        let thread = thread::Builder::new()
            .name("talaria-apply".into())
            .spawn(move || {
                while !over.load(Ordering::SeqCst) {
                    match listener.accept() {
                        // A caller that went away has nothing to be told.
                        Ok((stream, _)) => drop(answer(stream, &token, &mut work)),
                        Err(_) => thread::sleep(Duration::from_millis(30)),
                    }
                }
                work
            })?;
        Ok(Self { done, thread })
    }

    /// Stops listening, after a command that is running has ended.
    pub fn finish(self) -> Option<Work> {
        self.done.store(true, Ordering::SeqCst);
        self.thread.join().ok()
    }
}
