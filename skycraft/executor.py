"""Action executor: pyautogui for pointer/keys, checked against the watchdog.

The executor runs one validated, gate-approved action at a time and checks
the interrupt watchdog before and after every step, so a user grabbing the
mouse stops the agent mid-click, not after it.
"""

from __future__ import annotations

import time

import pyautogui

from .actions import Action
from .interrupt import InterruptWatcher

pyautogui.FAILSAFE = True  # slamming the mouse to a corner also aborts


class Executor:
    def __init__(self, watchdog: InterruptWatcher) -> None:
        self.watchdog = watchdog

    def run(self, action: Action) -> None:
        action.validate()
        self.watchdog.check()
        if action.kind == "click":
            pyautogui.click(action.x, action.y)
        elif action.kind == "double_click":
            pyautogui.doubleClick(action.x, action.y)
        elif action.kind == "right_click":
            pyautogui.rightClick(action.x, action.y)
        elif action.kind == "move":
            pyautogui.moveTo(action.x, action.y)
        elif action.kind == "type":
            pyautogui.typewrite(action.text, interval=0.02)
        elif action.kind == "key":
            pyautogui.press(action.key)
        elif action.kind == "scroll":
            pyautogui.scroll(action.scroll_dy or 0)
        elif action.kind == "wait":
            time.sleep(min(action.wait_s or 0, 10))
        elif action.kind == "done":
            return
        self.watchdog.check()
