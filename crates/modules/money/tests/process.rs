//! The real reader's process handling, with shell scripts in place of `uv` and the program.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use talaria_money::{Ask, ProcessReader, Reader};

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

/// A folder standing for the user's home, with a `uv` that makes a `python` running `program`.
/// The data folder is inside it, as it is on a real Mac.
fn ready(program: &str) -> (tempfile::TempDir, PathBuf, ProcessReader) {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().canonicalize().unwrap();
    let source = home.join("source");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(home.join("data/files")).unwrap();
    fs::write(source.join("run.py"), program).unwrap();
    fs::write(source.join("uv.lock"), "1\n").unwrap();
    fs::write(home.join("data/files/a.pdf"), "the statement\n").unwrap();
    let uv = home.join("uv");
    script(
        &uv,
        "mkdir -p \"$UV_PROJECT_ENVIRONMENT/bin\"\n\
         echo \"$@\" >> \"$UV_PROJECT_ENVIRONMENT/asked\"\n\
         printf '#!/bin/sh\\nexec /bin/bash \"$3\"\\n' > \"$UV_PROJECT_ENVIRONMENT/bin/python\"\n\
         chmod 700 \"$UV_PROJECT_ENVIRONMENT/bin/python\"",
    );
    let reader = ProcessReader::new(source, Some(uv))
        .home(home.clone())
        .limit(Duration::from_secs(5));
    let data = home.join("data");
    reader.set_up(&data, &AtomicBool::new(false)).unwrap();
    (dir, home, reader)
}

fn read(home: &Path, reader: &ProcessReader, passwords: &[String]) -> Result<String, String> {
    let data = home.join("data");
    reader
        .read(
            &data,
            &Ask {
                file: &data.join("files/a.pdf"),
                name: "a.pdf",
                passwords,
                unlocked: &data.join("files/a.unlocked"),
            },
            &AtomicBool::new(false),
        )
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

#[test]
fn it_is_set_up_once_and_asked_on_standard_input_only() {
    let (_dir, home, reader) =
        ready("echo \"args: $*\"; export -p; read -r asked; echo \"$asked\"");
    reader
        .set_up(&home.join("data"), &AtomicBool::new(false))
        .unwrap();
    let asked = fs::read_to_string(home.join("data/reader/asked")).unwrap();
    assert_eq!(asked.lines().count(), 1);
    assert!(asked.starts_with("sync --frozen --no-dev --project "));
    let said = read(&home, &reader, &["violet-secret".into()]).unwrap();
    assert!(said.contains("\"passwords\":[\"violet-secret\"]"), "{said}");
    assert_eq!(
        said.matches("violet-secret").count(),
        1,
        "not in arguments or environment"
    );
    assert!(!said.contains("CARGO"), "a small environment");
}

#[test]
fn the_program_reaches_only_what_reading_a_statement_needs() {
    let listening = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listening.local_addr().unwrap().port();
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = elsewhere.path().canonicalize().unwrap();
    let (_dir, home, reader) = ready("");
    let (h, o) = (home.display(), outside.display());
    let tries = [
        ("statement", format!("read -r x < '{h}/data/files/a.pdf'")),
        ("source", format!("read -r x < '{h}/source/uv.lock'")),
        ("unlocked", format!("echo x > '{h}/data/files/a.unlocked'")),
        ("temporary", "echo x > \"$TMPDIR/x\"".to_string()),
        ("network", format!("echo > /dev/tcp/127.0.0.1/{port}")),
        (
            "passwords",
            format!("read -r x < '{h}/data/passwords.json'"),
        ),
        ("private", format!("read -r x < '{h}/private'")),
        ("write-home", format!("echo x > '{h}/written'")),
        ("write-data", format!("echo x > '{h}/data/files/b.pdf'")),
        ("write-outside", format!("echo x > '{o}/written'")),
    ];
    let lines: Vec<String> = tries
        .iter()
        .map(|(name, tried)| format!("if {{ {tried}; }} >/dev/null 2>&1; then echo {name}; fi\n"))
        .collect();
    let program = lines.concat();
    fs::write(home.join("source/run.py"), program).unwrap();
    fs::write(home.join("data/passwords.json"), "secret\n").unwrap();
    fs::write(home.join("private"), "secret\n").unwrap();
    let reached = read(&home, &reader, &[]).unwrap();
    assert_eq!(
        reached.lines().collect::<Vec<_>>(),
        ["statement", "source", "unlocked", "temporary"]
    );
    assert!(!outside.join("written").exists() && !home.join("written").exists());
    assert_eq!(
        fs::read_dir(home.join("data")).unwrap().count(),
        3,
        "the temporary folder is gone: files, passwords and the environment stay"
    );
}

#[test]
fn it_can_start_no_other_process() {
    // The shell gives up where it may not start one, so this ends as a crash does.
    let (_dir, home, reader) = ready("/bin/echo started; echo went on");
    assert_eq!(
        read(&home, &reader, &[]),
        Err("The reader could not read it.".into())
    );
}

#[test]
fn one_that_hangs_is_ended() {
    let (_dir, home, reader) = ready("while :; do :; done");
    let reader = reader.limit(Duration::from_millis(500));
    let start = Instant::now();
    assert_eq!(
        read(&home, &reader, &[]),
        Err("Reading it took too long.".into())
    );
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn one_that_takes_too_much_memory_is_ended() {
    let (_dir, home, reader) = ready("printf -v much '%200000000s' ''; while :; do :; done");
    let reader = reader.memory(100_000_000).limit(Duration::from_secs(30));
    let start = Instant::now();
    assert_eq!(
        read(&home, &reader, &[]),
        Err("Reading it took too much memory.".into())
    );
    assert!(start.elapsed() < Duration::from_secs(25));
}

#[test]
fn a_crash_and_too_much_output_are_said() {
    let (_dir, home, reader) = ready("exit 3");
    assert_eq!(
        read(&home, &reader, &[]),
        Err("The reader could not read it.".into())
    );
    let (_dir, home, reader) = ready("while :; do printf '%100000s' x; done");
    let reader = reader.limit(Duration::from_secs(20));
    assert_eq!(
        read(&home, &reader, &[]),
        Err("The reader answered far more than a statement holds.".into())
    );
}

#[test]
fn without_uv_it_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let reader = ProcessReader::new(dir.path().into(), None);
    assert_eq!(
        reader.set_up(dir.path(), &AtomicBool::new(false)),
        Err("uv was not found. Install it, then restart Talaria.".into())
    );
}

/// The files under `folder`, leaving out what Python writes beside them.
fn files(folder: &Path, under: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() && !path.ends_with("__pycache__") {
            files(&path, under, found);
        } else if path.is_file() && path.extension().is_some_and(|e| e == "py" || e == "toml") {
            let inside = path.strip_prefix(under).unwrap();
            found.push(inside.to_string_lossy().into_owned());
        }
    }
}

/// The Mac app carries exactly what the reader runs from: a new folder of it must be listed.
#[test]
fn the_app_bundles_every_part_of_the_reader_and_nothing_more() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = root.join("helpers/statement-reader");
    let conf = fs::read_to_string(root.join("src-tauri/tauri.macos.conf.json")).unwrap();
    let conf: serde_json::Value = serde_json::from_str(&conf).unwrap();
    let listed: Vec<&str> = conf["bundle"]["resources"]
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.strip_prefix("../helpers/statement-reader/").unwrap())
        .collect();
    let mut needed = vec!["uv.lock".into()];
    files(&source.join("statement_reader"), &source, &mut needed);
    needed.extend(["run.py".into(), "pyproject.toml".into()]);
    for file in &needed {
        let folder = file.rsplit_once('/').map_or("", |f| f.0);
        let by_kind = format!("{folder}/*.py");
        assert!(
            listed.contains(&file.as_str())
                || (Path::new(file).extension().is_some_and(|e| e == "py")
                    && listed.contains(&by_kind.as_str())),
            "{file} is not bundled"
        );
    }
    for entry in listed {
        assert!(
            !entry.contains("test") && !entry.contains("fixture") && !entry.ends_with('*'),
            "{entry}"
        );
    }
}
