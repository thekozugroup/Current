#!/usr/bin/env python3
"""Starts what a release contains and checks that it works.

    python packaging/smoke.py [--version 1.2.3 --mcp path/to/current-mcp] [--app path/to/Current]

current-mcp has to answer an MCP `initialize` request with the right version and list its tools. The app has to
create its database and still run a few seconds later. Both use a data folder of their own.
"""

import argparse
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time


def check_mcp(program: str, version: str, data: str) -> None:
    messages = [
        {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "smoke", "version": "1"},
            },
        },
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
    ]
    server = subprocess.Popen(
        [program, "--data-dir", data], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8"
    )
    try:
        for message in messages:
            server.stdin.write(json.dumps(message) + "\n")
        server.stdin.flush()
        info = json.loads(server.stdout.readline())["result"]["serverInfo"]
        tools = json.loads(server.stdout.readline())["result"]["tools"]
    finally:
        server.kill()
        server.wait()
    if info["version"] != version:
        sys.exit(f"current-mcp says it is {info['version']}, not {version}")
    if not tools:
        sys.exit("current-mcp lists no tools")
    print(f"current-mcp {info['version']} answers and lists {len(tools)} tools")


def check_app(program: str, data: str) -> None:
    app = subprocess.Popen([program], env={**os.environ, "CURRENT_DATA_DIR": data})
    try:
        database = pathlib.Path(data, "current.db")
        deadline = time.monotonic() + 90
        while not database.exists():
            if app.poll() is not None:
                sys.exit(f"the app ended with status {app.returncode} before it opened its database")
            if time.monotonic() > deadline:
                sys.exit("the app did not open its database within 90 seconds")
            time.sleep(0.5)
        time.sleep(5)
        if app.poll() is not None:
            sys.exit(f"the app ended with status {app.returncode} soon after it started")
    finally:
        app.kill()
        app.wait()
    print("The app starts, opens its database and keeps running")


def main() -> None:
    options = argparse.ArgumentParser(description="Checks the programs of a release.")
    options.add_argument("--version", help="what current-mcp has to say it is")
    options.add_argument("--mcp")
    options.add_argument("--app")
    given = options.parse_args()
    if not given.mcp and not given.app:
        options.error("name --mcp, --app or both")
    if given.mcp and not given.version:
        options.error("--mcp needs --version")
    # Windows can keep a file of a program that just ended open for a moment.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        if given.mcp:
            check_mcp(given.mcp, given.version, os.path.join(folder, "mcp"))
        if given.app:
            check_app(given.app, os.path.join(folder, "app"))


if __name__ == "__main__":
    main()
