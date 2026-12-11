#!/usr/bin/env python3
"""Run on a native build host. Does not create virtual controllers or change settings."""
import argparse
import json
from pathlib import Path
import queue
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parent.parent


def invoke(exe, *args, expected=0):
    result = subprocess.run([str(exe), *map(str, args)], timeout=25, capture_output=True)
    if result.returncode != expected:
        raise RuntimeError(f"Command {args[0]}: exit {result.returncode}, expected {expected}")


def worker_smoke(exe):
    with subprocess.Popen([str(exe), "--worker"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, text=True, encoding="utf-8") as worker:
        lines = queue.Queue(maxsize=128)

        def reader():
            for line in worker.stdout:
                try:
                    lines.put(json.loads(line), timeout=1)
                except (ValueError, queue.Full) as error:
                    try:
                        lines.put({"Fatal": str(error)}, timeout=1)
                    except queue.Full:
                        pass
                    return

        threading.Thread(target=reader, daemon=True).start()
        try:
            worker.stdin.write('{"id":1,"command":{"Mode":"P1"}}\n')
            worker.stdin.flush()
            config_seen = False
            acknowledged = False
            deadline = time.monotonic() + 15
            while time.monotonic() < deadline:
                try:
                    event = lines.get(timeout=max(0.01, deadline-time.monotonic()))
                except queue.Empty:
                    break
                if "Fatal" in event:
                    raise RuntimeError(event["Fatal"])
                if "Configuration" in event:
                    config_seen = True
                if "Snapshot" in event:
                    if not config_seen:
                        raise RuntimeError("Snapshot preceded configuration")
                    snapshot = event["Snapshot"]
                    if snapshot["applied_request"] == 1:
                        if snapshot["active"] or snapshot["mode"] != "P1":
                            raise RuntimeError("Invalid inactive state")
                        acknowledged = True
                        break
            if not acknowledged:
                raise RuntimeError("Missing mode acknowledgement")
            worker.stdin.write('{"id":2,"command":"Shutdown"}\n')
            worker.stdin.flush()
            if worker.wait(timeout=8) != 0:
                raise RuntimeError("Worker failed on shutdown")
        finally:
            if worker.poll() is None:
                worker.kill()
                worker.wait(timeout=5)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("exe", type=Path)
    parser.add_argument("--offline-only", action="store_true")
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="portable-joy-smoke-") as temporary:
        directory = Path(temporary)
        version = directory / "version.json"
        invoke(exe, "--version-report", version)
        metadata = json.loads(version.read_text())
        assert metadata["version"] == "0.9.5"
        invoke(exe, "--version-report", version, expected=1)
        assert json.loads(version.read_text()) == metadata
        legacy = ROOT / "examples/legacy-binds.json"
        report = directory / "valid.json"
        invoke(exe, "--validate-config", legacy, report)
        assert json.loads(report.read_text())["valid"] is True
        migrated = directory / "migration"
        invoke(exe, "--migrate-config", legacy, migrated)
        assert (migrated / "original.json").read_bytes() == legacy.read_bytes()
        assert json.loads((migrated / "migration-report.json").read_text())["source_format"] == "legacy"
        assert (migrated / "preferences.json").is_file()
        invoke(exe, "--validate-config", migrated / "config.json", directory / "modern.json")
        invoke(exe, "--migrate-config", legacy, migrated, expected=1)
        assert (migrated / "original.json").read_bytes() == legacy.read_bytes()
        invoke(exe, "--validate-config", legacy, report, expected=1)
        invalid = directory / "invalid.json"
        invalid.write_text('{"version":999}', encoding="utf-8")
        failed_report = directory / "invalid-report.json"
        invoke(exe, "--validate-config", invalid, failed_report, expected=1)
        assert json.loads(failed_report.read_text())["valid"] is False
        recovered = directory / "recovery"
        current = migrated / "config.json"
        invoke(exe, "--recover-config", current, recovered)
        assert (recovered / "original.json").read_bytes() == current.read_bytes()
        assert json.loads((recovered / "config.json").read_text()) == json.loads(current.read_text())
        invoke(exe, "--recover-config", current, recovered, expected=1)
        invoke(exe, "--recover-config", legacy, directory / "legacy-recovery", expected=1)
        assert not (directory / "legacy-recovery").exists()
        invoke(exe, "--recover-config", invalid, directory / "invalid-recovery", expected=1)
        assert not (directory / "invalid-recovery").exists()
        if not args.offline_only:
            diagnostics = directory / "diagnostics.json"
            invoke(exe, "--diagnostics", diagnostics)
            data = json.loads(diagnostics.read_text())
            assert data["version"] == "0.9.5"
            if data["native"].get("bridge", {}).get("status") != "ok":
                raise RuntimeError("Native bridge load probe did not succeed")
            # Check the embedded bridge without an externally supplied extraction directory.
            invoke(exe, "--check-output")
            invoke(exe, "--check-bridge")
            # These invalid requests must return before creating any virtual devices.
            invoke(exe, "--probe-output", "1", directory / "unused.json", expected=2)
            assert not (directory / "unused.json").exists()
            invoke(exe, "--probe-output", "2", diagnostics, expected=1)
            assert json.loads(diagnostics.read_text()) == data
            invoke(exe, "--probe-output", "2", directory / "missing" / "probe.json", expected=1)
            invoke(exe, "--probe-feedback", "1", directory / "feedback-invalid.json", expected=2)
            assert not (directory / "feedback-invalid.json").exists()
            worker_smoke(exe)
            for invalid_frame in (b"not-json\n", b'{"id":1'):
                result = subprocess.run([str(exe), "--worker"], input=invalid_frame,
                                        timeout=15, capture_output=True)
                assert result.returncode != 0, "Invalid IPC command did not fail"
                events = [json.loads(line) for line in result.stdout.splitlines()]
                assert any("Fatal" in event for event in events), "Missing IPC failure event"
    print("Release smoke checks passed (no virtual output created).")


if __name__ == "__main__":
    main()
