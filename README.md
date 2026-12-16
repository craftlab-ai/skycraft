# skycraft

Open-source real-time desktop agent for Windows and Linux. It watches your
screen, turns a plain-text instruction into structured actions through a
computer-use model API, executes them on your mouse and keyboard, and lets
you take control back instantly at any moment.

Inspired by OpenAI's Skydive research demo (December 2026), rebuilt as an
open, auditable project. Not affiliated with OpenAI.

**Status: early prototype.** The loop, safety gate, interrupt watchdog and
local logging are scaffolded and testable. The model client is a stub until
we wire a real computer-use API and measure what latency is actually
achievable. Do not expect the reaction speeds OpenAI reported: those came
from co-designed model and infrastructure that public APIs do not offer.

![Concept mockup](docs/craftdesk-agent-mockup.png)

*Concept mockup: the agent organizing a Downloads folder, with the next
action always visible, a confirmation card before anything irreversible,
and a local action log. Product name and data in the image are fictional.*

## Why this exists

- **Windows and Linux first.** The Skydive demo launched macOS-only.
- **Open and auditable.** Open code, a local log of every action, and no
  single-vendor lock-in on the model layer.
- **You always win.** Any mouse movement or key press from you pauses the
  agent mid-step. That is a safety requirement, not a feature.

## Quick start

```bash
pip install -e ".[dev]"
pytest
skycraft "organize the Downloads folder by file type" --max-steps 20
```

Requires Python 3.10+. On Linux you may need `python3-tk` and X11 for
pyautogui. Everything runs locally; the only network call planned is the
model API you configure yourself.

## How it works

```
You (text command; voice in phase 2)
   |
Desktop client (Python)
   |- capture:   mss frames at 5-10 fps
   |- executor:  pyautogui / pynput
   |- safety:    gate before the executor, never after
   |- interrupt: user-input watchdog with absolute priority
   |- log:       every action + before/after screenshots, local only
   |
Model layer (your API key): computer-use model -> structured actions
```

See [docs/plan.md](docs/plan.md) for the full project plan and
[AGENTS.md](AGENTS.md) for build instructions aimed at coding agents.

## License

MIT
