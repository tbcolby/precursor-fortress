"""Renode capture sequence for the fortress sim (not yet run).

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app fortress --script ../precursor-fortress/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_help.png")
    ctl.inject_line("")                    # Enter: start
    ctl.sleep(1.0)
    shot("02_map.png")
    ctl.timed_key("Down", after=0.5)
    ctl.inject_string("d")                 # dwarf list
    ctl.sleep(1.0)
    shot("03_dwarves.png")
    ctl.inject_line("")                    # Enter: one of them
    ctl.sleep(1.0)
    shot("03_person.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.timed_key("BackSpace", after=1.0)  # back to the map
    ctl.inject_string("b")                 # build menu
    ctl.sleep(1.0)
    shot("04_build.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.inject_string("l")                 # log
    ctl.sleep(1.0)
    shot("05_log.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.timed_key("F4", after=1.0)         # leave the app
    return failures
