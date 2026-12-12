"""Measure a local indexed query in an isolated Windows Island profile."""
import argparse
import ctypes as ct
from ctypes import wintypes as wt
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def wait_for(check, timeout=10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        result = check()
        if result:
            return result
        time.sleep(0.025)
    raise RuntimeError(f"Timed out waiting for {check.__name__}")


class Packet(ct.Structure):
    _fields_ = [("magic", ct.c_size_t), ("length", wt.DWORD), ("buffer", ct.c_void_p)]


class ProcessEntry(ct.Structure):
    _fields_ = [("size", wt.DWORD), ("refs", wt.DWORD), ("pid", wt.DWORD),
                ("heap", ct.c_size_t), ("module", wt.DWORD), ("threads", wt.DWORD),
                ("parent", wt.DWORD), ("priority", wt.LONG), ("flags", wt.DWORD),
                ("exe", wt.WCHAR * 260)]


def workers(parent, executable):
    kernel = ct.windll.kernel32
    kernel.CreateToolhelp32Snapshot.restype = wt.HANDLE
    snapshot = kernel.CreateToolhelp32Snapshot(2, 0)
    if snapshot == ct.c_void_p(-1).value:
        raise ct.WinError()
    entry = ProcessEntry()
    entry.size = ct.sizeof(entry)
    result = []
    try:
        more = kernel.Process32FirstW(wt.HANDLE(snapshot), ct.byref(entry))
        while more:
            if entry.parent == parent and entry.exe.casefold() == executable.casefold():
                result.append(entry.pid)
            more = kernel.Process32NextW(wt.HANDLE(snapshot), ct.byref(entry))
        return result
    finally:
        kernel.CloseHandle(wt.HANDLE(snapshot))


def usage(proc):
    handle = wt.HANDLE(int(proc._handle))
    times = [ct.c_ulonglong() for _ in range(4)]
    if not ct.windll.kernel32.GetProcessTimes(handle, *(ct.byref(t) for t in times)):
        raise ct.WinError()

    class Memory(ct.Structure):
        _fields_ = [("size", wt.DWORD), ("faults", wt.DWORD),
                    ("peak_ws", ct.c_size_t), ("working_set", ct.c_size_t),
                    ("other", ct.c_size_t * 6)]
    mem = Memory()
    mem.size = ct.sizeof(mem)
    if not ct.windll.psapi.GetProcessMemoryInfo(handle, ct.byref(mem), mem.size):
        raise ct.WinError()
    return (times[2].value + times[3].value) / 1e7, mem.working_set / (1024 ** 2)


def measure(args, root):
    user = ct.windll.user32
    user.FindWindowW.argtypes = [wt.LPCWSTR, wt.LPCWSTR]
    user.FindWindowW.restype = wt.HWND
    user.GetForegroundWindow.restype = wt.HWND
    user.SendMessageTimeoutW.argtypes = [wt.HWND, wt.UINT, ct.c_size_t, ct.c_ssize_t,
                                         wt.UINT, wt.UINT, ct.POINTER(ct.c_size_t)]
    if user.FindWindowW(args.window_class, None):
        raise RuntimeError("Close the existing Island with this window class first")
    original = user.GetForegroundWindow()
    log = root / "latency.log"
    env = dict(os.environ, APPDATA=str(root), LOCALAPPDATA=str(root),
               KENSAKU_DATA_DIR=str(args.index.resolve()), KENSAKU_CLI=str(args.cli.resolve()),
               ISLAND_DOCUMENT_PERF_LOG=str(log))
    proc = subprocess.Popen([str(args.island.resolve())], env=env)
    try:
        def find_window():
            if proc.poll() is not None:
                raise RuntimeError("Test Island exited at startup")
            hwnd = user.FindWindowW(args.window_class, None)
            pid = wt.DWORD()
            if hwnd:
                user.GetWindowThreadProcessId(hwnd, ct.byref(pid))
            return hwnd if pid.value == proc.pid else None

        hwnd = wait_for(find_window)
        def run_query():
            offset = log.stat().st_size if log.exists() else 0
            user.AllowSetForegroundWindow(proc.pid)
            payload = ct.create_string_buffer(json.dumps(dict(
                v=1, app="PieWheel", kind="document_search", body=args.query)).encode())
            packet = Packet(0x50574845, len(payload.raw) - 1, ct.addressof(payload))
            result = ct.c_size_t()
            if not user.SendMessageTimeoutW(hwnd, 74, 0, ct.addressof(packet), 2, 2000,
                                            ct.byref(result)) or result.value != 1:
                raise RuntimeError("Island refused search IPC")
            def samples():
                if not log.exists():
                    return None
                with log.open("rb") as f:
                    f.seek(offset)
                    events = {r[0]: int(r[1]) for line in f if (r := line.split())
                              and len(r) == 3 and r[2] == b"ms"}
                if b"ipc_to_input_paint" in events and b"edit_to_first_hits" in events:
                    return events[b"ipc_to_input_paint"], events[b"edit_to_first_hits"]
            sample = wait_for(samples)
            user.SendMessageW(hwnd, 0x102, 27, 0)
            time.sleep(.45)
            return sample

        cold = run_query()
        pids = workers(proc.pid, args.cli.name)
        assert len(pids) == 1, pids
        warm = []
        for _ in range(args.runs):
            warm.append(run_query())
            assert workers(proc.pid, args.cli.name) == pids, "Worker was duplicated or replaced"
        report = {"cold_ms": cold, "warm_runs": len(warm)}
        for name, values in zip(("input", "hits"), zip(*warm)):
            report["warm_" + name + "_median_ms"] = statistics.median(values)
            report["warm_" + name + "_p95_ms"] = sorted(values)[math.ceil(.95 * len(values)) - 1]
        start = time.monotonic()
        cpu, ram = usage(proc)
        wait_for(lambda: not workers(proc.pid, args.cli.name), timeout=75)
        elapsed = time.monotonic() - start
        end_cpu, end_ram = usage(proc)
        report.update(idle_seconds=round(elapsed, 1), island_cpu_percent_one_core=round(
            100 * (end_cpu - cpu) / elapsed, 2), island_working_set_mib=[round(ram,1),round(end_ram,1)],
            after_expiry_ms=run_query())
        print(json.dumps(report, indent=2), flush=True)
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait(5)
        if original:
            user.SetForegroundWindow(original)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("island", "cli", "index"):
        parser.add_argument("--" + flag, type=Path, required=True)
    parser.add_argument("--query", required=True, help="A query with a known match in this index")
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--window-class", default="DynamicRustNativeIsland")
    args = parser.parse_args()
    if args.runs < 1 or not args.index.is_dir() or not args.cli.is_file() or not args.island.is_file():
        parser.error("Provide valid paths and a positive sample count")
    with tempfile.TemporaryDirectory() as profile:
        measure(args, Path(profile))
