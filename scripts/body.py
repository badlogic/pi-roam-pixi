#!/usr/bin/env python3
"""For working on the body: starts it as the plugin would, does what the lines say, and prints what it answers.

    body.py PROGRAM LINE...      a LINE is a request ({"do": "look"}) or a number of seconds to wait
"""
import json
import struct
import subprocess
import sys
import threading
import time

body = subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE)


def listen():
    while head := body.stdout.read(4):
        frame = body.stdout.read(struct.unpack("<I", head)[0])
        kind = {1: "hello", 3: "answer", 4: "failure", 5: "event"}[frame[0]]
        print(f"{time.monotonic() - start:6.2f} {kind} {struct.unpack('<I', frame[1:5])[0]} {frame[5:].decode()}", flush=True)


start = time.monotonic()
threading.Thread(target=listen, daemon=True).start()
print(f"pid {body.pid}", flush=True)
for at, line in enumerate(sys.argv[2:], 1):
    said = json.loads(line)
    if isinstance(said, dict):
        data = json.dumps(said).encode()
        body.stdin.write(struct.pack("<IBI", len(data) + 5, 2, at) + data)
        body.stdin.flush()
    else:
        time.sleep(said)
body.stdin.close()
print("ended with", body.wait(5))
