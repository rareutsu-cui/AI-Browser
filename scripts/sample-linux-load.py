#!/usr/bin/env python3
"""Read-only Linux process-family sampling; never reads command lines or chat data."""

import argparse
import csv
from dataclasses import dataclass
from datetime import datetime
import math
import os
from pathlib import Path
import sys
import time


@dataclass
class Process:
    pid: int
    parent: int
    name: str
    started: int
    ticks: int
    rss: int
    read_bytes: int | None
    write_bytes: int | None


def snapshot():
    processes = {}
    for directory in Path('/proc').iterdir():
        if not directory.name.isdecimal():
            continue
        try:
            stat = (directory / 'stat').read_text()
            # comm can contain spaces and parentheses; fields after the last ')' are fixed.
            end = stat.rindex(')')
            fields = stat[end + 2:].split()
            io = {}
            try:
                io = dict(line.split(': ', 1) for line in
                          (directory / 'io').read_text().splitlines())
            except (OSError, ValueError):
                pass
            pid = int(directory.name)
            processes[pid] = Process(
                pid, int(fields[1]), stat[stat.index('(') + 1:end],
                int(fields[19]), int(fields[11]) + int(fields[12]),
                int(fields[21]) * os.sysconf('SC_PAGE_SIZE'),
                int(io['read_bytes']) if 'read_bytes' in io else None,
                int(io['write_bytes']) if 'write_bytes' in io else None,
            )
        except (OSError, ValueError, IndexError):
            continue  # Process exited while reading, or access was denied.
    return processes


def family(processes, tracked):
    # Keep descendants already seen, even if their parent exits. Check start time for PID reuse.
    selected = {pid for pid, start in tracked.items()
                if pid in processes and processes[pid].started == start}
    while True:
        children = {p.pid for p in processes.values() if p.parent in selected}
        added = children - selected
        if not added:
            break
        selected.update(added)
    tracked.update({pid: processes[pid].started for pid in selected})
    return {pid: processes[pid] for pid in selected}


def counter_delta(current, previous):
    if current is None or previous is None:
        return ''
    return max(0, current - previous)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pid', type=int, help='AI-Browser root PID (auto-detect if omitted)')
    parser.add_argument('--seconds', type=float, default=30)
    parser.add_argument('--interval', type=float, default=5)
    args = parser.parse_args()
    if any(not math.isfinite(value) or value <= 0
           for value in (args.seconds, args.interval)):
        parser.error('--seconds and --interval must be finite and positive')
    processes = snapshot()
    roots = [args.pid] if args.pid else [p.pid for p in processes.values()
                                       if p.name == 'ai-browser']
    if not roots or any(pid not in processes for pid in roots):
        parser.error('AI-Browser is not running; start it or specify --pid')
    tracked = {pid: processes[pid].started for pid in roots}
    previous = family(processes, tracked)
    writer = csv.writer(sys.stdout)
    writer.writerow(['time', 'pid', 'name', 'cpu_percent_one_core', 'rss_mib',
                     'disk_read_bytes', 'disk_write_bytes'])
    tick_rate = os.sysconf('SC_CLK_TCK')
    started = last = time.monotonic()
    while last - started < args.seconds:
        time.sleep(min(args.interval, args.seconds - (last - started)))
        processes = snapshot()
        now = time.monotonic()
        current = family(processes, tracked)
        timestamp = datetime.now().astimezone().isoformat(timespec='seconds')
        for pid, process in sorted(current.items()):
            old = previous.get(pid)
            same = old is not None and old.started == process.started
            cpu = (max(0, process.ticks - old.ticks) / tick_rate /
                   (now - last) * 100) if same else None
            writer.writerow([
                timestamp, pid, process.name, '' if cpu is None else f'{cpu:.2f}',
                f'{process.rss / 1024 / 1024:.2f}',
                counter_delta(process.read_bytes, old.read_bytes) if same else '',
                counter_delta(process.write_bytes, old.write_bytes) if same else '',
            ])
        sys.stdout.flush()
        if not current:
            break
        previous, last = current, now


if __name__ == '__main__':
    main()
