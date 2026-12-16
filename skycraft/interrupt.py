"""User-input watchdog: the user always wins.

Any real mouse movement or key press from the user (especially Esc) pauses
the agent mid-step. This is a safety requirement, not a feature: the agent
must never fight the user for the cursor.
"""

from __future__ import annotations

import threading

from pynput import keyboard, mouse


class InterruptWatcher:
    """Sets an event the moment the user touches mouse or keyboard."""

    def __init__(self) -> None:
        self.interrupted = threading.Event()
        self._listeners: list = []

    def start(self) -> None:
        def on_user_input(*_args) -> None:
            self.interrupted.set()

        self._listeners = [
            mouse.Listener(on_move=on_user_input, on_click=on_user_input, on_scroll=on_user_input),
            keyboard.Listener(on_press=on_user_input),
        ]
        for listener in self._listeners:
            listener.start()

    def stop(self) -> None:
        for listener in self._listeners:
            listener.stop()
        self._listeners = []

    def reset(self) -> None:
        self.interrupted.clear()

    def check(self) -> None:
        """Raise InterruptedError if the user took control back."""
        if self.interrupted.is_set():
            raise InterruptedError("user input detected; agent paused")
