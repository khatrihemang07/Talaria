//! `talaria-apply`: the one program a session drives the page with. It only carries words to the
//! attempt's socket and prints what comes back.

use std::io::{self, IsTerminal, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The word the program is started with, and the name of the script in an attempt's folder.
pub(crate) const COMMAND: &str = "talaria-apply";
pub(crate) const SOCKET: &str = "TALARIA_APPLY_SOCKET";
pub(crate) const TOKEN: &str = "TALARIA_APPLY_TOKEN";

#[derive(Serialize, Deserialize)]
pub(crate) struct Ask {
    pub token: String,
    pub args: Vec<String>,
    pub input: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Answer {
    pub ok: bool,
    pub text: String,
}

fn ask(socket: &str, ask: &Ask) -> io::Result<Answer> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(Duration::from_mins(10)))?;
    stream.write_all(&serde_json::to_vec(ask)?)?;
    stream.shutdown(Shutdown::Write)?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(serde_json::from_str(&reply)?)
}

/// Runs `talaria-apply` with the words that follow it, and returns the exit code. A host calls
/// this before anything else when its first argument is `talaria-apply`.
pub fn command(args: impl IntoIterator<Item = String>) -> i32 {
    let args: Vec<String> = args.into_iter().collect();
    let (Ok(socket), Ok(token)) = (std::env::var(SOCKET), std::env::var(TOKEN)) else {
        let _ = writeln!(
            io::stderr(),
            "talaria-apply only works inside a session Talaria started."
        );
        return 2;
    };
    let mut input = String::new();
    let reads = matches!(
        args.first().map(String::as_str),
        Some("do" | "next" | "submit")
    );
    if reads && !io::stdin().is_terminal() {
        let _ = io::stdin().take(1024 * 1024).read_to_string(&mut input);
    }
    match ask(&socket, &Ask { token, args, input }) {
        Ok(answer) => {
            let _ = writeln!(io::stdout(), "{}", answer.text);
            i32::from(!answer.ok)
        }
        Err(e) => {
            let _ = writeln!(io::stderr(), "Talaria did not answer: {e}");
            2
        }
    }
}
