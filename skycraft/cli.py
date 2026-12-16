"""Text-command entry point. Voice input lands in phase 2."""

from __future__ import annotations

import argparse

from .agent import Agent


def main() -> None:
    parser = argparse.ArgumentParser(
        prog="skycraft",
        description="Open-source real-time desktop agent. You can interrupt it at any time: move the mouse or press any key.",
    )
    parser.add_argument("instruction", help="what you want the agent to do, in plain text")
    parser.add_argument("--max-steps", type=int, default=40)
    parser.add_argument("--fps", type=float, default=8.0, help="screen capture rate")
    parser.add_argument("--log-dir", default="logs")
    args = parser.parse_args()

    agent = Agent()
    print("[skycraft] starting. Move the mouse or press a key to interrupt instantly.")
    agent.run(args.instruction, max_steps=args.max_steps)
    print("[skycraft] stopped. Full action log in", args.log_dir)


if __name__ == "__main__":
    main()
