"""Versioned action schema.

Every model provider must translate its output into these actions before
the executor sees them. The format is versioned so the model layer can be
swapped without rewriting the executor.
"""

from __future__ import annotations

import time
from dataclasses import dataclass, field, asdict
from typing import Any

SCHEMA_VERSION = 1


@dataclass
class Action:
    """One structured desktop action proposed by the model layer."""

    kind: str  # click | double_click | right_click | move | type | key | scroll | wait | done
    x: int | None = None
    y: int | None = None
    text: str | None = None
    key: str | None = None
    scroll_dy: int | None = None
    wait_s: float | None = None
    reason: str = ""

    def validate(self) -> None:
        known = {"click", "double_click", "right_click", "move", "type", "key", "scroll", "wait", "done"}
        if self.kind not in known:
            raise ValueError(f"unknown action kind: {self.kind!r}")
        if self.kind in {"click", "double_click", "right_click", "move"}:
            if self.x is None or self.y is None:
                raise ValueError(f"{self.kind} needs x and y")
        if self.kind == "type" and self.text is None:
            raise ValueError("type needs text")
        if self.kind == "key" and not self.key:
            raise ValueError("key needs a key name")
        if self.kind == "wait" and (self.wait_s is None or self.wait_s < 0):
            raise ValueError("wait needs a non-negative wait_s")


@dataclass
class ActionRecord:
    """One executed (or blocked) action, written to the local log."""

    action: Action
    ts: float = field(default_factory=time.time)
    outcome: str = "pending"  # executed | blocked | failed | interrupted
    screenshot_before: str | None = None
    screenshot_after: str | None = None
    detail: str = ""

    def to_dict(self) -> dict[str, Any]:
        d = asdict(self)
        d["schema_version"] = SCHEMA_VERSION
        return d
