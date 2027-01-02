"""Runs only the filter process for a few seconds and prints what it reports.

    python tools/try_filter.py [filter] [seconds] [picture.png]

With a picture, the filter is made visible for captures. That needs a debug build."""
import json, os, subprocess, sys, threading, time

name = sys.argv[1] if len(sys.argv) > 1 else "teal-and-amber"
seconds = float(sys.argv[2]) if len(sys.argv) > 2 else 6
picture = sys.argv[3] if len(sys.argv) > 3 else None
env = dict(os.environ)
if picture:
    env["SCREENLUT_SEE_FILTER"] = "1"
look = {"filter": name, "strength": 100}
setup = {"Setup": {"sdr": look, "hdr": look, "own": {}, "skip": [], "nowhere": False, "anchor": "Film", "method": "GraphicsCapture" if "wgc" in sys.argv[4:] else "Automatic",
                   "quality": next((q for q in ("Full", "Light", "Basic") if q.lower() in sys.argv[4:]), "Automatic"),
                   "split": "split" in sys.argv[4:]}}
child = subprocess.Popen([os.path.abspath(os.environ.get("EXE", "target/debug/screenlut.exe")), "--role", "filter"],
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
start, last, longest, lines = time.time(), time.time(), 0.0, []

def read():
    global last, longest
    for line in child.stdout:
        now = time.time()
        longest, last = max(longest, now - last), now
        message = json.loads(line)
        if message != "Beat":
            lines.append((now - start, message))

threading.Thread(target=read, daemon=True).start()
child.stdin.write((json.dumps(setup) + "\n").encode())
child.stdin.flush()
if picture:
    time.sleep(2.5)
    subprocess.run(["powershell", "-NoProfile", "-Command", f"""
        Add-Type -AssemblyName System.Drawing, System.Windows.Forms
        $b = [Windows.Forms.SystemInformation]::VirtualScreen
        $i = New-Object Drawing.Bitmap $b.Width, $b.Height
        [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
        $i.Save('{picture}')"""])
while time.time() - start < seconds and child.poll() is None:
    time.sleep(0.1)
child.stdin.close()
code = child.wait(5)
for at, message in lines[:2] + lines[-3:]:
    print(f"{at:5.1f} s", json.dumps(message))
print(f"{len(lines)} reports, longest silence {longest * 1000:.0f} ms, exit {code}")
