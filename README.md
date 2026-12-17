# Skycraft

Skycraft is an independent Windows desktop assistant project, being implemented in Rust. It is being built from a written product specification rather than by carrying forward another application's source code.

**Status: early clean-room rewrite.** The current app is a UI foundation only: it does not capture the screen, call a model, control applications, or provide voice, routines, or MCP yet. The interface explicitly reports that requests are not executed until those components are implemented.

## Build on Windows

Install the Rust MSVC toolchain and the `x86_64-pc-windows-msvc` target. In PowerShell 5.1, from this directory:

```powershell
$env:CARGO_TARGET_DIR = "C:\ft"
cargo run --target x86_64-pc-windows-msvc
```

## Project rules

- Keep the app, platform integration, and task engine in Rust.
- Implement from `docs/product-spec.md`; do not copy implementation source from other projects.
- Keep secrets outside the repository and never print them in logs.
- Do not claim a feature is implemented until its tests and Windows behavior are verified.
