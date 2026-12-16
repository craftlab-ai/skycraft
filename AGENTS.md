# AGENTS.md — build instructions for coding agents

You are continuing an early prototype. Read this before writing code.

## What this project is

An open-source, real-time desktop agent for Windows and Linux: screen
capture in, structured actions out, executed on mouse and keyboard, with
the user always able to interrupt instantly. Full context and the phase
plan live in [docs/plan.md](docs/plan.md).

## Non-negotiable invariants

1. **The user always wins.** Any real user input (mouse move, key press)
   must pause the agent mid-step. Never queue actions past an interrupt.
2. **The safety gate runs before the executor, never after.** Irreversible
   actions (send, delete, purchase) require explicit per-occurrence user
   confirmation until the phase-3 classifier exists.
3. **Everything stays local except the model call.** Screenshots and logs
   never leave the machine. Say so plainly wherever data handling changes.
4. **One versioned action schema** (`skycraft/actions.py`). New model
   providers translate into it; the executor never changes for a provider.
5. **Be honest about capability.** No "real-time" or speed claims in docs
   or README until latency is measured on a public API (plan section 6.1).

## Architecture (current)

| Module | Role |
| --- | --- |
| `skycraft/capture.py` | mss frames at a fixed rate |
| `skycraft/actions.py` | versioned Action schema + ActionRecord |
| `skycraft/executor.py` | pyautogui/pynput execution, watchdog-checked |
| `skycraft/interrupt.py` | user-input watchdog, absolute priority |
| `skycraft/safety.py` | fixed-list gate; phase-3 classifier slots in here |
| `skycraft/logger.py` | JSONL action log + before/after screenshots, local |
| `skycraft/agent.py` | the loop; `ModelClient` protocol is the seam |
| `skycraft/cli.py` | text command entry point |

## What to do next, in order

1. **Wire a real model client** behind `ModelClient.propose` (Claude
   computer-use tool or OpenAI computer-use via API). Keep the stub for
   tests. Measure end-to-end latency per action and write the number down
   in docs/plan.md section 6.1 before any real-time claim.
2. **Demo tasks**: web form fill, folder organization, report from a
   spreadsheet. Each must be interruptible at any point.
3. Phase 2: streaming voice input (local Whisper or a realtime
   transcription API), continuous capture instead of on-demand frames,
   on-screen overlay showing the action about to happen.
4. Phase 3: two-stage safety classifier, replayable recorded skills.

## Conventions

- Python 3.10+, stdlib first; dependencies stay minimal and pinned in
  `pyproject.toml`.
- All files, comments and docs in English.
- No email addresses in any file. Contact happens via the GitHub profile.
- Tests with pytest: `pytest` must pass before opening a PR.
- Changes land via pull request; `main` is protected (PR-only, no force
  push, no deletions, no admin bypass).
- Never commit screenshots from a real user session into the repo; the
  `logs/` directory is gitignored runtime output.

## Validate before you code

- Which model API is configured and what it costs per hour (plan 6.2/6.3).
- On Linux: pyautogui needs X11; check before touching the executor.
- New irreversible-action patterns belong in `safety.py`'s fixed list
  with a test in `tests/`.
