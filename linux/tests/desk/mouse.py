"""Une souris branchée au bureau d'essai, par le protocole zwlr_virtual_pointer_v1."""

import os
import socket
import struct
import time

LEFT, RIGHT = 0x110, 0x111
MANAGER = "zwlr_virtual_pointer_manager_v1"
DISPLAY, REGISTRY, SYNC, SEAT, MAKER, POINTER = range(1, 7)


def text(said):
    said = said.encode() + b"\0"
    return struct.pack("I", len(said)) + said.ljust(-(-len(said) // 4) * 4, b"\0")


class Mouse:
    def __init__(self, size):
        self.size = size
        self.line = socket.socket(socket.AF_UNIX)
        self.line.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.ask(DISPLAY, 1, struct.pack("I", REGISTRY))
        self.ask(DISPLAY, 0, struct.pack("I", SYNC))
        names = self.globals()
        for kind, number in (("wl_seat", SEAT), (MANAGER, MAKER)):
            said = struct.pack("I", names[kind]) + text(kind) + struct.pack("II", 1, number)
            self.ask(REGISTRY, 0, said)
        self.ask(MAKER, 0, struct.pack("II", SEAT, POINTER))

    def ask(self, whom, what, given=b""):
        self.line.sendall(struct.pack("II", whom, (len(given) + 8) << 16 | what) + given)

    def globals(self):
        """Ce que propose le bureau : leur numéro, par leur nom."""
        names, heard = {}, b""
        while True:
            heard += self.line.recv(65536)
            while len(heard) >= 8:
                whom, what = struct.unpack("II", heard[:8])
                length = what >> 16
                if len(heard) < length:
                    break
                given, heard = heard[8:length], heard[length:]
                if whom == SYNC:
                    return names
                if whom == REGISTRY and what & 0xFFFF == 0:
                    number, size = struct.unpack("II", given[:8])
                    names[given[8:8 + size - 1].decode()] = number

    def act(self, what, *given):
        now = int(time.monotonic() * 1000) & 0xFFFFFFFF
        self.ask(POINTER, what, struct.pack(f"{len(given) + 1}I", now, *given))
        self.ask(POINTER, 4)
        time.sleep(0.03)

    def move(self, x, y):
        self.act(1, int(x), int(y), *self.size)

    def press(self, button=LEFT):
        self.act(2, button, 1)

    def release(self, button=LEFT):
        self.act(2, button, 0)

    def click(self, button=LEFT):
        self.press(button)
        self.release(button)
