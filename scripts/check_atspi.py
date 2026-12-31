"""Exercise a Linux GUI binary in an isolated X11 and AT-SPI session."""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time


def check(binary):
    with tempfile.TemporaryDirectory(prefix="numera-atspi-") as home:
        env = dict(os.environ, HOME=home, XDG_RUNTIME_DIR=home, XDG_CONFIG_HOME=home,
                   XDG_DATA_HOME=home, LANG="C.UTF-8", LC_ALL="C.UTF-8",
                   NUMERA_DICTIONARIES_FILE=str(Path(home) / "dictionaries.json"),
                   XDG_CACHE_HOME=home, GSETTINGS_BACKEND="memory", LIBGL_ALWAYS_SOFTWARE="1")
        for key in ("WAYLAND_DISPLAY", "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS"):
            env.pop(key, None)
        subprocess.run(["xvfb-run", "-a", "-e", "/dev/stderr", "dbus-run-session",
                        "--", sys.executable, __file__, "--private-session", binary], env=env, check=True, timeout=100)


def inspect_tree(binary):
    def call(bus, dest, path, method, *args):
        return subprocess.check_output(
            ["gdbus", "call", *bus, "--dest", dest, "--object-path", path,
             "--method", method, *args], encoding="utf-8", timeout=10)

    session = (["--session"], "org.a11y.Bus", "/org/a11y/bus")
    address = call(*session, "org.a11y.Bus.GetAddress").split("'")[1]
    bus = ["--address", address]
    for prop in ("IsEnabled", "ScreenReaderEnabled"):
        call(*session, "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", prop, "<true>")
    root = "/org/a11y/atspi/accessible/root"
    app = subprocess.Popen([binary])
    try:
        # AccessKit registers its root before the first frame supplies the controls.
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if app.poll() is not None:
                raise RuntimeError(f"Numera exited before publishing its UI ({app.returncode})")
            children = call(bus, "org.a11y.atspi.Registry", root,
                            "org.a11y.atspi.Accessible.GetChildren")
            for dest in re.findall(r"'(:\d+\.\d+)'", children):
                tree = call(bus, dest, "/org/a11y/atspi/cache", "org.a11y.atspi.Cache.GetItems")
                labels = ("Numera", "Text", "Markings", "Numbers", "Quantities", "Date & time",
                          "Codes", "Formulas", "My dictionaries", "JSON", "Server")
                if all(label in tree for label in labels):
                    print("Linux AT-SPI exposed all seven tasks, My dictionaries, JSON and Server")
                    return
            time.sleep(0.5)
        raise RuntimeError("The Numera controls did not appear in the AT-SPI cache")
    finally:
        if app.poll() is None:
            app.terminate()
        app.wait(timeout=5)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--private-session":
        inspect_tree(sys.argv[2])
    elif len(sys.argv) == 2:
        check(Path(sys.argv[1]).resolve())
    else:
        raise SystemExit("Usage: python scripts/check_atspi.py PATH_TO_NUMERA_GUI")
