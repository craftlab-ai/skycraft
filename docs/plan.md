# Project plan: real-time computer-control agent

Inspired by OpenAI's Skydive (December 14, 2026). Planning document for
CraftLab AI. Not a copy of the product: the version a solo developer can
build, reusing what already exists in the open.

## 1. What Skydive proved (the basis of this plan)

Documented by OpenAI:

- The computer-use bottleneck was not model capability, it was loop
  latency (screenshot, send, act, new screenshot). Replacing the loop with
  a continuous video stream of the screen plus voice as direct audio gave
  17x to 26x reaction speed.
- Accuracy was unchanged: same model, same success rate on OSWorld 2.1,
  just 5x+ faster per task (2 min vs 11 min).
- User input always beats the agent: moving the mouse retakes control
  instantly.
- Safety had to become real time: a probe on the model's activations plus
  a second review system, blocking before the action.
- High cost: 5h/week consumes the entire allowance of the US$ 100 plan.

Marketing / not verifiable:

- All numbers are self-reported. Nobody has reproduced the benchmarks.
- "A fraction of a human's time" depends on the task and ignores the time
  spent correcting mistakes.
- The 300 clicks/min speed comes from co-designed model and
  infrastructure. It is not reproducible with public APIs, and that
  defines what an independent project can promise.

## 2. Product concept

A desktop agent that sees the screen in real time, hears commands by voice
or text, and operates mouse and keyboard, with the user always able to
interrupt. Niche differentiators versus Skydive:

1. **Windows and Linux first.** Skydive is macOS-only at launch. Most
   users and most Brazilian companies are on Windows.
2. **Open and auditable.** Open code, local logs of every action, no
   single-model-vendor dependency.
3. **Vertical workflow focus** (support, data entry, backoffice) instead
   of "do anything".

Reuse: asclepio-ai-agent-browser already covers the agent-browsing-the-web
layer. This project extends the same pattern from the browser to the whole
desktop, reusing action orchestration and memory.

## 3. MVP (4 to 6 weeks, solo dev)

Minimum scope that demonstrates the concept end to end:

- Continuous screen capture (5 to 10 fps) on Windows, with `mss`.
- Action loop: frames + user instruction go to a computer-use model via
  API (Claude with the computer-use tool, or OpenAI's computer-use model
  via API), which returns structured actions (click, type, scroll, wait).
- Action execution with `pyautogui`/`pynput`.
- **Instant interruption:** any mouse movement or Esc pauses the agent
  mid-step. This is a safety requirement, not a feature.
- Confirmation before irreversible actions: send a message, delete a
  file, confirm a purchase. Fixed list in the MVP.
- Local log of every action with before and after screenshots.
- Text commands in the MVP; voice lands in phase 2.

Done criteria: complete 3 demo tasks (fill a web form, organize files in
a folder, build a report from a spreadsheet) with user interruption
possible at any moment.

## 4. Later phases

**Phase 2 — voice and real time (6 to 8 weeks)**

- Streaming voice input (local Whisper or a realtime transcription API),
  with the agent starting the first step while the user is still
  describing the task.
- Raise capture to a continuous stream instead of on-demand frames,
  measuring end-to-end latency (capture -> model -> action).
- Simple on-screen overlay showing what the agent will click before it
  clicks.

**Phase 3 — reliability and memory**

- Two-stage safety: a fast classifier (small local model) reviews each
  proposed action before execution; suspicious actions go to user review.
  The buildable version of OpenAI's probe.
- Workflow memory: record successful action sequences as replayable
  "skills", cutting model cost on repeated tasks.
- Scheduled routines and triggers (new spreadsheet in a folder, email
  received).

**Phase 4 — product**

- Windows packaging (installer), opt-in telemetry, site and docs.
- Own public benchmark on OSWorld or a Brazilian task set (nota fiscal,
  bank sites, web ERP), published with methodology. Strong portfolio and
  CraftLab content.

## 5. Proposed architecture

```
User (voice/text)
      |
Desktop client (Python, Windows/Linux)
  |- Capture: mss / frame stream
  |- Executor: pyautogui, pynput
  |- Safety gate: forbidden-action list + classifier (phase 3)
  |- Interrupt: user-input watchdog, absolute priority
  |- Local log: actions + screenshots
      |
Model layer (API)
  |- Computer-use model (vision -> structured actions)
  |- Voice transcription (phase 2)
  |- Fallback between providers
```

Design decisions:

- Everything local except the model call. No screen goes anywhere besides
  the chosen API, and that is made explicit to the user.
- The safety gate runs before the executor, never after.
- One versioned action format, so the model can be swapped without
  rewriting the executor.

## 6. Decisions that still need validation

1. **Real latency achievable on a public API.** OpenAI reached 300
   clicks/min with its own model and infra. With API round-trips, the
   realistic number is much lower. Measure in the MVP before promising
   "real time".
2. **Which computer-use model for the MVP.** Compare cost, latency and
   per-task success across available API options; vendor marketing
   numbers do not answer this.
3. **Cost per hour of use.** Skydive showed high-speed computer use is
   expensive (5h/week on a US$ 100 plan). Validate the MVP's cost/hour
   and whether phase-3 recorded skills lower it enough.
4. **Safety without access to model activations.** OpenAI's probe reads
   inside the model; via API that does not exist. Validate whether an
   external second-pass classifier reaches an acceptable block rate.
5. **Privacy as a product.** Screens contain sensitive data. Define what
   may leave for the API, whether fields (password, tax ID) get redacted
   before sending, and how to explain it to the user.
6. **Platform risk.** Skydive arriving on Windows could close
   differentiator 1. The defense is open code, the own benchmark and the
   vertical workflows OpenAI will not localize for Brazil.

## 7. What this plan is not

- Not an attempt to beat Skydive's speed: without own infrastructure that
  is neither achievable nor necessary for the niche.
- It uses no real data from anyone besides the user on their own machine.
- No model capability was assumed without validation in the MVP.
