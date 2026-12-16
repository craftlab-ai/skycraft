"""Continuous screen capture with mss.

Grabs frames at a fixed rate. Frames stay on this machine; nothing leaves
except what the caller explicitly sends to the chosen model API.
"""

from __future__ import annotations

import time
from dataclasses import dataclass

import mss
from PIL import Image


@dataclass
class Frame:
    image: Image.Image
    ts: float


class ScreenCapture:
    """Captures the primary monitor at a target frame rate."""

    def __init__(self, fps: float = 8.0, monitor: int = 1) -> None:
        if fps <= 0:
            raise ValueError("fps must be positive")
        self.fps = fps
        self.monitor = monitor
        self._sct = mss.mss()

    def grab(self) -> Frame:
        raw = self._sct.grab(self._sct.monitors[self.monitor])
        img = Image.frombytes("RGB", raw.size, raw.bgra, "raw", "BGRX")
        return Frame(image=img, ts=time.time())

    def frames(self):
        """Yield frames at roughly the target rate until the caller stops."""
        interval = 1.0 / self.fps
        while True:
            start = time.time()
            yield self.grab()
            elapsed = time.time() - start
            if elapsed < interval:
                time.sleep(interval - elapsed)
