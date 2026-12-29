"""Samples the program gdb was started with; see profile-frame.sh."""

import collections
import os
import random
import re
import subprocess

import gdb

SAMPLES = int(os.environ["SAMPLES"])
INSIDE = "otf-treeframe-layout/lib.rs layout"

gdb.execute("set pagination off")
gdb.execute("set print thread-events off")
gdb.execute("starti", to_string=True)
pid = gdb.selected_inferior().pid


def run_on():
    """Lets the program run some ms more. The signal comes from outside, as
    gdb's own Python does not run while the program does."""
    with subprocess.Popen(["sh", "-c", f"sleep 0.00{random.randint(3, 9)}; kill -INT {pid}"]):
        gdb.execute("continue", to_string=True)


def label(frame):
    """Where a function is, and its name without generic arguments; `None`
    for the standard library and the allocator, whose time is its caller's."""
    name = re.sub(r"::h[0-9a-f]{16}$", "", frame.name() or "?")
    while True:
        less = re.sub(r"<([^<>]*) as [^<>]*>", r"\1", name)
        less = re.sub(r"(::)?<[^<>]*>", "", less)
        if less == name:
            break
        name = less
    table = frame.find_sal().symtab
    path = table.fullname() if table else ""
    if "/rustlib/" in path or "/rustc/" in path or "/library/" in path or not path:
        return None
    # crate/file.rs, from here or the registry.
    path = re.search(r"^.*/([^/]+)/src/(.+)$", path)
    return f"{re.sub(r'-[0-9.]+$', '', path[1])}/{path[2]} {name.split('::')[-1]}" if path else None


own, total, seen = collections.Counter(), collections.Counter(), 0
while seen < SAMPLES:
    run_on()
    frame, stack = gdb.newest_frame(), []
    while frame is not None:
        if (name := label(frame)) is not None:
            stack.append(name)
        frame = frame.older()
    if INSIDE not in stack:
        continue
    stack = stack[: stack.index(INSIDE)]
    seen += 1
    if stack:
        own[stack[0]] += 1
    total.update(set(stack))
gdb.execute("kill", to_string=True)

for title, counts, most in (("self", own, 25), ("total", total, 60)):
    print(f"\n{title:>6}  of {seen} samples in layout")
    for name, n in counts.most_common(most):
        print(f"{100 * n / seen:5.1f}%  {name}")
