"""Core invariants: action schema validation and the safety gate."""

import pytest

from skycraft.actions import Action
from skycraft.safety import SafetyGate


def test_click_needs_coordinates():
    with pytest.raises(ValueError):
        Action(kind="click").validate()


def test_unknown_kind_rejected():
    with pytest.raises(ValueError):
        Action(kind="format_c_drive").validate()


def test_type_needs_text():
    with pytest.raises(ValueError):
        Action(kind="type").validate()


def test_gate_blocks_irreversible_text():
    gate = SafetyGate()
    d = gate.review(Action(kind="type", text="confirm purchase"))
    assert not d.allowed and d.needs_confirmation


def test_gate_blocks_shift_delete():
    gate = SafetyGate()
    d = gate.review(Action(kind="key", key="shift+delete"))
    assert not d.allowed and d.needs_confirmation


def test_gate_allows_plain_click():
    gate = SafetyGate()
    d = gate.review(Action(kind="click", x=10, y=10))
    assert d.allowed and not d.needs_confirmation
