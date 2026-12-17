# Skycraft product specification

This document captures the required user-visible behavior for an independent Rust/Windows desktop assistant. It is a requirements document, not copied implementation code.

## Product goals

- Windows-first desktop app with a compact panel opened from the system tray.
- Main panel approximately 360 logical pixels wide, adapted to Windows taskbar placement, DPI, multi-monitor layouts, keyboard navigation, and accessibility.
- Keep the original workflow's familiar capabilities while implementing the system independently in Rust.
- Never imply that a request executed when the task engine did not execute it.

## Main experiences

1. **Home:** branded header and status, task input, microphone/shortcut affordance, safety/mode selector, active task card, recent tasks, and navigation.
2. **Task progress:** show real events and elapsed time from the engine; distinguish planning, waiting for consent, running, completion, cancellation, and failure.
3. **Onboarding:** explain provider setup, data sharing, Windows permissions, voice setup when available, and an optional practice flow. Consent must be explicit and revocable.
4. **Settings:** section navigation and editable controls for provider/model, voice, safety, shortcuts, privacy, and application behavior. Disabled features must be clearly marked as unavailable.
5. **History:** searchable task list and detail view with real event timings, result, copy, and safe replay/preview.
6. **Windows integrations:** tray flyout, global shortcut, microphone input, screen capture, accessibility/UI Automation, and controlled input. Each integration needs tests and explicit user consent before it can observe or act.
7. **Later integrations:** routines and MCP, implemented behind explicit permissions and visible status.

## Safety and privacy requirements

- Default to preview-only behavior; no clicks or keystrokes unless the user has explicitly enabled an acting mode.
- Show what screen/app data is sent to a provider before the first send and while a task is active.
- Store credentials through an OS-appropriate secret store; do not commit credentials or write them to logs.
- Bind private-app mode to the selected window and fail closed if the target cannot be verified.
- Provide an immediate stop action and release any held input when a task ends or is interrupted.
- Record task progress from actual engine events, never fabricated timeline entries or timings.

## Clean-room implementation constraints

- Source files in this repository must be authored from this specification and independently designed interfaces.
- Dependencies may provide general-purpose UI, networking, and Windows API bindings; do not copy another application's implementation.
- Document provenance/licenses for any third-party code or assets that are intentionally incorporated.
- Keep the public description factual and avoid calling the project a clone or claiming unimplemented features.

## Acceptance milestones

- **Foundation:** this Rust app launches and navigation works without contacting a provider or controlling Windows.
- **Provider:** credential-safe configuration, request/response handling, cancellation, and tests with a local fake provider.
- **Capture:** opt-in capture with preview, private-window binding, DPI/multi-monitor tests, and no hidden collection.
- **Task engine:** typed event protocol, real timeline, dry-run, consent-gated actions, interruption safety, and history persistence.
- **Parity completion:** onboarding, settings, voice/shortcut, history details, routines/MCP where supported, and manual Windows validation for all states.
