"""The agent loop: capture -> model -> gate -> execute -> log.

The model layer is deliberately pluggable: `propose(frame, instruction)`
returns a list of Actions. The MVP ships with a stub so the loop is
testable end to end without an API key; wire a real computer-use model
(Claude computer use tool, or OpenAI computer-use via API) behind the same
method and measure latency before promising anything "real time".
"""

from __future__ import annotations

from typing import Protocol

from .actions import Action, ActionRecord
from .capture import Frame, ScreenCapture
from .executor import Executor
from .interrupt import InterruptWatcher
from .logger import ActionLogger
from .safety import SafetyGate


class ModelClient(Protocol):
    def propose(self, frame: Frame, instruction: str) -> list[Action]:
        ...


class StubModel:
    """Placeholder model: reports the task done. Replace with a real API."""

    def propose(self, frame: Frame, instruction: str) -> list[Action]:
        return [Action(kind="done", reason="stub model: no actions proposed")]


class Agent:
    def __init__(
        self,
        model: ModelClient | None = None,
        capture: ScreenCapture | None = None,
        executor: Executor | None = None,
        gate: SafetyGate | None = None,
        logger: ActionLogger | None = None,
        watchdog: InterruptWatcher | None = None,
    ) -> None:
        self.model = model or StubModel()
        self.watchdog = watchdog or InterruptWatcher()
        self.capture = capture or ScreenCapture()
        self.executor = executor or Executor(self.watchdog)
        self.gate = gate or SafetyGate()
        self.logger = logger or ActionLogger()

    def step(self, instruction: str) -> str:
        frame = self.capture.grab()
        shot_before = self.logger.save_shot(frame, "before")
        for action in self.model.propose(frame, instruction):
            rec = ActionRecord(action=action, screenshot_before=shot_before)
            try:
                self.watchdog.check()
                decision = self.gate.review(action)
                if not decision.allowed:
                    if self.gate.confirm_with_user(action, decision):
                        decision = decision.__class__(allowed=True, needs_confirmation=False)
                    else:
                        rec.outcome = "blocked"
                        rec.detail = decision.reason
                        self.logger.record(rec)
                        continue
                self.executor.run(action)
                rec.outcome = "executed"
            except InterruptedError:
                rec.outcome = "interrupted"
                self.logger.record(rec)
                return "interrupted"
            except Exception as exc:  # keep the loop alive; the log tells the story
                rec.outcome = "failed"
                rec.detail = str(exc)
            self.logger.record(rec)
            if action.kind == "done":
                return "done"
        return "ok"

    def run(self, instruction: str, max_steps: int = 40) -> None:
        self.watchdog.start()
        try:
            for _ in range(max_steps):
                status = self.step(instruction)
                if status in {"done", "interrupted"}:
                    break
        finally:
            self.watchdog.stop()
