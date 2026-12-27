"""What the program may let out: its result, its counted log lines, and nothing else."""

import json
import os
import signal
import stat
import subprocess
import sys
import tomllib
from pathlib import Path

from statement_reader.open.sniff import sniff
from statement_reader.open.unlock import unlock

from .conftest import FILES

SOURCE = Path(__file__).parent.parent
SECRET = "SECRET-FROM-THE-FILE"


def run(code: str, stdin: str = "", env: dict | None = None) -> subprocess.CompletedProcess:
    prelude = f"import sys; sys.path.append({str(SOURCE)!r})\n"
    return subprocess.run([sys.executable, "-I", "-B", "-c", prelude + code], input=stdin.encode(),
                          capture_output=True, check=False, env=env)


def broken_run(body: str) -> subprocess.CompletedProcess:
    """The command with its reading step replaced by `body`."""
    code = f"""
import os, warnings
from statement_reader import cli
def process(request):
{body}
cli.process = process
raise SystemExit(cli.main())
"""
    return run(code, json.dumps({"version": 2, "file_path": "x", "passwords": [SECRET]}))


def test_an_unexpected_error_logs_its_type_and_nothing_it_holds():
    done = broken_run(f"    raise RuntimeError({SECRET!r})")
    assert done.returncode == 1 and done.stdout == b""
    assert [json.loads(line) for line in done.stderr.splitlines()] == [{"event": "crash", "error": "RuntimeError"}]


def test_what_a_library_prints_or_warns_is_dropped():
    done = broken_run(f"""    print({SECRET!r})
    print({SECRET!r}, file=sys.stderr)
    warnings.warn({SECRET!r})
    os.write(1, {SECRET!r}.encode())
    os.write(2, {SECRET!r}.encode())
    from statement_reader.contract import Result
    return Result(outcome="unsupported")""")
    assert done.returncode == 0
    assert SECRET.encode() not in done.stdout + done.stderr
    assert json.loads(done.stdout)["outcome"] == "unsupported"


def test_a_request_of_the_wrong_shape_is_refused_quietly():
    for text in ("[1]", '"x"', "{"):
        done = run("from statement_reader import cli\nraise SystemExit(cli.main())", text)
        assert done.returncode == 2 and b"Traceback" not in done.stderr, text


def test_no_socket_can_be_made_once_the_reader_runs():
    done = run("""
import socket
from statement_reader import cli
cli.refuse_network()
try:
    socket.socket()
except RuntimeError:
    raise SystemExit(0)
raise SystemExit(1)
""")
    assert done.returncode == 0, done.stderr


def test_the_reader_imports_nothing_that_talks_to_a_network():
    banned = ("socket", "urllib", "http", "ssl", "requests", "ftplib", "smtplib")
    for path in (SOURCE / "statement_reader").rglob("*.py"):
        for line in path.read_text().splitlines():
            words = line.split()
            if words[:1] in (["import"], ["from"]):
                assert words[1].split(".")[0] not in banned, f"{path.name}: {line}"


def test_the_reader_limits_its_own_processor_time():
    done = run("""
import resource
from statement_reader import cli, limits
limits.limit_cpu()
raise SystemExit(0 if resource.getrlimit(resource.RLIMIT_CPU)[0] == limits.MAX_CPU_SECONDS == 60 else 1)
""")
    assert done.returncode == 0, done.stderr


def test_a_read_that_never_ends_is_stopped_by_the_system():
    done = run("""
from statement_reader import limits
limits.MAX_CPU_SECONDS = 1
limits.limit_cpu()
while True:
    pass
""")
    assert done.returncode == -signal.SIGXCPU


def test_text_is_utf8_whatever_the_callers_locale():
    request = json.dumps({"version": 2, "file_path": str(FILES / "encrypted.pdf"),
                          "passwords": ["pässwörd€", "synth1234"]}, ensure_ascii=False)
    done = run("from statement_reader import cli\nraise SystemExit(cli.main())", request,
               env={**os.environ, "LC_ALL": "en_US.ISO8859-1"})
    assert done.returncode == 0 and json.loads(done.stdout.decode())["unlocked_with"] == 1


def test_a_decrypted_copy_is_for_its_owner_only(tmp_path):
    for name, password in (("encrypted.pdf", "synth1234"), ("encrypted_sheet.xlsx", "xlsx2026")):
        out = tmp_path / name
        unlock(str(FILES / name), sniff(str(FILES / name)), [password], str(out))
        assert stat.S_IMODE(out.stat().st_mode) == 0o600


def test_set_up_pins_one_python_and_compiles_because_reads_never_write_bytecode():
    project = tomllib.loads((SOURCE / "pyproject.toml").read_text())
    assert project["project"]["requires-python"] == "==3.12.*"
    assert project["tool"]["uv"] == {"package": False, "compile-bytecode": True}
