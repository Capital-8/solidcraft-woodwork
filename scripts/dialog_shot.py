"""A picture of a Woodwork dialog, from the SolidCraft app running on this computer
(.agents/skills/woodwork-screenshots/SKILL.md, "Dialogs").

    python scripts/dialog_shot.py drawers-dialog after cabinet --choose kind=Drawers
    python scripts/dialog_shot.py slides-dialog before settings-drawers --menu "Drawer settings"

Opens the entry's dialog from the ribbon (a settings section through the Woodwork settings menu),
picks the drop-down options given (`--choose field=Option title`, field as in plugin.json), takes
the window's picture, crops it to the dialog and saves dist/shots/<name>-<side>.png; then closes
the dialog without running it. The app must have a design open, and the Woodwork of that side
installed (Preferences > Plugins). It talks to the app over its control channel (the port and
token SolidCraft writes to %LOCALAPPDATA%/SolidCraft/control, or SOLIDCRAFT_CONTROL_PORT).
"""
import json
import os
import socket
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "dist" / "shots"


class App:
    def __init__(self):
        folder = Path(os.environ.get("LOCALAPPDATA", Path.home() / ".local" / "share")) / "SolidCraft" / "control"
        port = os.environ.get("SOLIDCRAFT_CONTROL_PORT") or (folder / "current.port").read_text().strip()
        self.token = (folder / f"{port}.token").read_text().strip()
        self.sock = socket.create_connection(("127.0.0.1", int(port)), timeout=60)
        self.reader, self.n = self.sock.makefile("r", encoding="utf-8"), 0

    def call(self, method, params=None):
        self.n += 1
        request = {"id": self.n, "method": method, "params": params or {}}
        if self.token:
            request["token"], self.token = self.token, None
        self.sock.sendall((json.dumps(request) + "\n").encode())
        while True:  # a late reply to an earlier call comes first: skip it
            line = self.reader.readline()
            if line.strip() and json.loads(line).get("id") in (None, self.n):
                reply = json.loads(line)
                break
        if not reply.get("ok", True):
            raise SystemExit(f"{method}: {reply.get('error')}")
        return reply["result"]

    def handle(self, name=None, ends=None, prefix=""):
        """A UI element's point; it can take a frame or two to appear."""
        for _ in range(50):
            for h in self.call("ui.handles", {"prefix": prefix}):
                if h["name"] == name or (ends and h["name"].startswith("dialog:") and h["name"].endswith(ends)):
                    return h["x"], h["y"]
            time.sleep(0.1)
        raise SystemExit(f"Nothing called {name or '...' + ends} in the app's window.")

    def click(self, at):
        # The app reacts to a pointer that arrives, as a hand's does: move there first.
        self.call("ui.move", {"x": at[0] - 20, "y": at[1]})
        self.call("ui.move", {"x": at[0], "y": at[1]})
        time.sleep(0.3)
        self.call("ui.click", {"x": at[0], "y": at[1]})


def main(argv):
    args = list(argv)
    def options(flag):
        found = []
        while flag in args:
            i = args.index(flag)
            found.append(args[i + 1])
            del args[i:i + 2]
        return found
    menu, choose = options("--menu"), [c.split("=", 1) for c in options("--choose")]
    if len(args) != 3 or args[1] not in ("before", "after") or any(len(c) != 2 for c in choose):
        raise SystemExit(__doc__)
    name, side, entry = args
    app = App()
    if app.call("ui.inspect").get("dialog"):  # one left open closes first, without running
        app.call("ui.key", {"key": "Escape"})
        time.sleep(0.5)
    try:
        for _ in range(3):  # a click the app was too busy to take is tried again
            if menu:  # the settings sections are in the ribbon's Woodwork settings menu
                app.click(app.handle("button:plugin_group:woodwork:0"))
                time.sleep(0.5)
                app.click(app.handle(f"menu:{menu[0]}"))
            else:
                app.click(app.handle(f"toolbar:plugin_entry:woodwork:{entry}"))
            for _ in range(30):
                if app.call("ui.inspect").get("dialog"):
                    break
                time.sleep(0.1)
            else:
                continue
            break
        app.handle("dialog:close")
        time.sleep(1.5)  # the rows settle as the dialog's hook shows and hides them
        for field, option in choose:
            app.click(app.handle(f"plugin_dialog:field:{field}"))
            time.sleep(0.4)
            app.click(app.handle(ends=f":{option}", prefix="dialog:"))
            time.sleep(1.0)
        close, run = app.handle("dialog:close"), app.handle("plugin_dialog:run")
        OUT.mkdir(parents=True, exist_ok=True)
        png = OUT / f"{name}-{side}.png"
        app.call("ui.screenshot", {"path": str(png)})
    finally:
        app.call("ui.key", {"key": "Escape"})  # closes the dialog (or a menu) without running it
    # The dialog lies left of its close button (about 375 px wide), from its title to below Run;
    # the crop leaves out the rest of the window (recent files, paths, other designs).
    from PIL import Image
    box = (int(close[0] - 376), int(close[1] - 20), int(close[0] + 24), int(run[1] + 26))
    Image.open(png).crop(box).save(png, optimize=True)
    print(png.relative_to(ROOT))


if __name__ == "__main__":
    main(sys.argv[1:])
