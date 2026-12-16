"""Local action log: every action, with before/after screenshots.

The log is the audit trail. It lives on the user's machine only, as JSONL
plus PNG files, and is never uploaded.
"""

from __future__ import annotations

import json
import time
from pathlib import Path

from .actions import ActionRecord
from .capture import Frame


class ActionLogger:
    def __init__(self, log_dir: str | Path = "logs") -> None:
        self.dir = Path(log_dir)
        self.dir.mkdir(parents=True, exist_ok=True)
        self.shots = self.dir / "shots"
        self.shots.mkdir(exist_ok=True)
        self._path = self.dir / "actions.jsonl"

    def save_shot(self, frame: Frame, label: str) -> str:
        name = f"{int(frame.ts * 1000)}-{label}.png"
        path = self.shots / name
        frame.image.save(path)
        return str(path)

    def record(self, rec: ActionRecord) -> None:
        with self._path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(rec.to_dict(), ensure_ascii=False) + "\n")

    def tail(self, n: int = 20) -> list[dict]:
        if not self._path.exists():
            return []
        lines = self._path.read_text(encoding="utf-8").splitlines()[-n:]
        return [json.loads(line) for line in lines]
