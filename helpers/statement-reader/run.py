"""Reads one statement file. Run with the set-up environment's own Python: `python -I -B run.py`."""

import sys
from pathlib import Path

# `-I` leaves this folder off the path. Last place, so nothing here can stand in for a library.
sys.path.append(str(Path(__file__).resolve().parent))

from statement_reader.cli import main  # noqa: E402

sys.exit(main())
