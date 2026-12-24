"""Runs a real `kiseri` session on a scratch SQLite database and records its output with timing.

Usage: python3 scripts/record-cli.py <path to the kiseri binary>
Writes src/generated/cli.json. The video cuts idle time but shows the output unchanged.
"""

import json
import os
import pty
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KISERI = Path(sys.argv[1]).resolve()
COMMANDS = [
    "kiseri migration:create create_wizard_table",
    "cat migrations/00000001_create_wizard_table.sql",
    "kiseri migration:run",
    "kiseri migration:status",
    "echo '-- edited later' >> migrations/00000001_create_wizard_table.sql",
    "kiseri migration:status",
    'kiseri sql "select name, batch, executed_at from kiseri_migration"',
]


def record(command, cwd):
    main, child = pty.openpty()
    env = {"PATH": f"{KISERI.parent}:{os.environ['PATH']}", "HOME": cwd, "TERM": "xterm-256color"}
    started = time.monotonic()
    process = subprocess.Popen(["sh", "-c", command], cwd=cwd, env=env, stdin=child, stdout=child, stderr=child)
    os.close(child)
    events = []
    while True:
        try:
            chunk = os.read(main, 65536)
        except OSError:
            break
        if not chunk:
            break
        events.append([round(time.monotonic() - started, 4), chunk.decode().replace("\r\n", "\n")])
    os.close(main)
    if process.wait() != 0:
        sys.exit(f"`{command}` failed: {events}")
    return {"command": command, "events": events}


# A fixed, short path, because the CLI prints it; mkdir fails when the folder is someone else's.
folder = Path("/tmp/hogwarts")
folder.mkdir()
try:
    subprocess.run([KISERI, "init"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
    (folder / ".env").write_text("DATABASE_URL=sqlite:hogwarts.db\n")
    session = [record(command, str(folder)) for command in COMMANDS]
finally:
    shutil.rmtree(folder)

version = subprocess.run([KISERI, "--version"], check=True, capture_output=True, text=True).stdout.strip()
(ROOT / "src/generated/cli.json").write_text(json.dumps({"version": version, "session": session}, indent=2) + "\n")
