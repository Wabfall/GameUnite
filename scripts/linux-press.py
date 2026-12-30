#!/usr/bin/env python3
"""What a hand does on a program's window, through Linux's accessibility (AT-SPI):

    python3 scripts/linux-press.py <pid> list
    python3 scripts/linux-press.py <pid> press <label>

It prints the elements that have a label, or presses the first button that has this one.
"""

import sys

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

BUTTONS = {"push button", "button", "link", "toggle button", "page tab", "menu item"}


def programs(pid):
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        program = desktop.get_child_at_index(i)
        if program and program.get_process_id() == pid:
            yield program


def walk(element, depth=0):
    yield element, depth
    if depth > 80:
        return
    for i in range(element.get_child_count()):
        try:
            child = element.get_child_at_index(i)
            if child:
                yield from walk(child, depth + 1)
        except GLib.Error:
            continue  # gone while the page changed


def matches(text, wanted):
    return text == wanted or text.startswith((wanted + " ", wanted + "\n"))


def main():
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    pid, what = int(sys.argv[1]), sys.argv[2]
    for program in programs(pid):
        for element, depth in walk(program):
            try:
                role, text = element.get_role_name(), element.get_name() or ""
                if what == "list" and text:
                    print(" " * min(depth, 20) + f"{role} {text[:160]}")
                elif what == "press" and role in BUTTONS and matches(text, sys.argv[3]):
                    action = element.get_action_iface()
                    if action and action.do_action(0):
                        return 0
            except GLib.Error:
                continue
    return 0 if what == "list" else 1


sys.exit(main())
