"""Safety gate: runs BEFORE the executor, never after.

The MVP uses a fixed list of irreversible action patterns that require an
explicit yes from the user on every occurrence. A two-stage classifier
(fast local model reviewing every proposed action) is planned for phase 3;
the gate interface is designed so it can slot in without touching the
executor.
"""

from __future__ import annotations

from dataclasses import dataclass

from .actions import Action

# Substrings that mark typed text or key combos as potentially irreversible.
# Fixed list on purpose for the MVP: predictable beats clever here.
IRREVERSIBLE_TEXT_HINTS = (
    "confirm purchase",
    "place order",
    "send message",
    "delete permanently",
    "format disk",
)

IRREVERSIBLE_KEY_COMBOS = (
    ("shift", "delete"),  # permanent delete on Windows
)


@dataclass
class GateDecision:
    allowed: bool
    needs_confirmation: bool
    reason: str = ""


class SafetyGate:
    """Classifies each proposed action before it may run."""

    def review(self, action: Action) -> GateDecision:
        if action.kind == "type" and action.text:
            low = action.text.lower()
            for hint in IRREVERSIBLE_TEXT_HINTS:
                if hint in low:
                    return GateDecision(
                        allowed=False,
                        needs_confirmation=True,
                        reason=f"typed text matches irreversible pattern: {hint!r}",
                    )
        if action.kind == "key" and action.key:
            parts = {p.strip().lower() for p in action.key.split("+")}
            for combo in IRREVERSIBLE_KEY_COMBOS:
                if set(combo) <= parts:
                    return GateDecision(
                        allowed=False,
                        needs_confirmation=True,
                        reason=f"key combo is irreversible: {action.key!r}",
                    )
        return GateDecision(allowed=True, needs_confirmation=False)

    def confirm_with_user(self, action: Action, decision: GateDecision) -> bool:
        """Ask the user to approve a blocked action. Default is deny."""
        answer = input(
            f"\n[skycraft] action needs your confirmation ({decision.reason})\n"
            f"           {action.kind} {action.text or action.key or ''}\n"
            "           allow once? [y/N] "
        )
        return answer.strip().lower() == "y"
