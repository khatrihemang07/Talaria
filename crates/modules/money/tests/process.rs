//! The real reader's process handling, with shell scripts in place of `uv` and the program.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use talaria_money::{Ask, ProcessReader, Reader};

fn script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

/// A folder with a `uv` that makes a `python` running `program`.
fn ready(program: &str) -> (tempfile::TempDir, ProcessReader) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("run.py"), program).unwrap();
    fs::write(source.join("uv.lock"), "1").unwrap();
    let uv = dir.path().join("uv");
    script(
        &uv,
        "mkdir -p \"$UV_PROJECT_ENVIRONMENT/bin\"\n\
         echo \"$@\" >> \"$UV_PROJECT_ENVIRONMENT/asked\"\n\
         printf '#!/bin/sh\\nexec /bin/sh \"$3\"\\n' > \"$UV_PROJECT_ENVIRONMENT/bin/python\"\n\
         chmod 700 \"$UV_PROJECT_ENVIRONMENT/bin/python\"",
    );
    let reader = ProcessReader::new(source, Some(uv)).limit(Duration::from_millis(500));
    reader.set_up(dir.path(), &AtomicBool::new(false)).unwrap();
    (dir, reader)
}

fn read(dir: &Path, reader: &ProcessReader, passwords: &[String]) -> Result<String, String> {
    let file: PathBuf = dir.join("a.pdf");
    reader
        .read(
            dir,
            &Ask {
                file: &file,
                name: "a.pdf",
                passwords,
                unlocked: &dir.join("open"),
            },
            &AtomicBool::new(false),
        )
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

#[test]
fn it_is_set_up_once_and_asked_on_standard_input_only() {
    let (dir, reader) = ready("echo \"args: $*\"; env; cat");
    reader.set_up(dir.path(), &AtomicBool::new(false)).unwrap();
    let asked = fs::read_to_string(dir.path().join("reader/asked")).unwrap();
    assert_eq!(asked.lines().count(), 1);
    assert!(asked.starts_with("sync --frozen --no-dev --project "));
    let said = read(dir.path(), &reader, &["violet-secret".into()]).unwrap();
    assert!(said.contains("\"passwords\":[\"violet-secret\"]"));
    assert_eq!(
        said.matches("violet-secret").count(),
        1,
        "not in arguments or environment"
    );
    assert!(!said.contains("CARGO"), "a small environment");
}

#[test]
fn one_that_hangs_is_killed_with_what_it_started() {
    let (dir, reader) = ready("sleep 30 & echo $! > child; wait");
    let start = Instant::now();
    assert_eq!(
        read(dir.path(), &reader, &[]),
        Err("Reading it took too long.".into())
    );
    assert!(start.elapsed() < Duration::from_secs(5));
    let child = fs::read_to_string(dir.path().join("child")).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let alive = std::process::Command::new("/bin/kill")
        .args(["-0", child.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(!alive.success());
}

#[test]
fn one_that_ends_but_leaves_a_child_does_not_hold_the_queue() {
    let (dir, reader) = ready("sleep 30 & echo done");
    let start = Instant::now();
    assert_eq!(read(dir.path(), &reader, &[]), Ok("done\n".into()));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_crash_and_too_much_output_are_said() {
    let (dir, reader) = ready("exit 3");
    assert_eq!(
        read(dir.path(), &reader, &[]),
        Err("The reader could not read it.".into())
    );
    let (dir, reader) = ready("yes | head -c 40000000");
    let reader = reader.limit(Duration::from_secs(20));
    assert_eq!(
        read(dir.path(), &reader, &[]),
        Err("The reader answered far more than a statement holds.".into())
    );
}

#[test]
fn without_uv_it_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let reader = ProcessReader::new(dir.path().into(), None);
    assert_eq!(
        reader.set_up(dir.path(), &AtomicBool::new(false)),
        Err("uv was not found. Install it, then try again.".into())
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
