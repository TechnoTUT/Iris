#!/usr/bin/env python3
"""Functional tests for iris, using a pseudo terminal as the UART.

The program runs with -b (break made by a 0x00 byte at a slow baud rate), so a
frame on the pty reads: 0x00 (break), 0x00 (start code), then the channels.
Break and mark timing cannot be checked on a pty; that needs a logic analyzer
on real hardware (see docs/design.md).
"""
import os
import select
import socket
import struct
import subprocess
import sys
import time
import unittest

BIN = os.path.join(os.path.dirname(__file__), "..", "iris")
HDR = b"Art-Net\x00"


def artdmx(universe, data, seq=1):
    return (HDR + struct.pack("<H", 0x5000) + struct.pack(">H", 14)
            + bytes([seq, 0]) + struct.pack("<H", universe) + struct.pack(">H", len(data)) + data)


def artaddress(net=0x7F, sub=0x7F, out=0x7F, name=b"", long_name=b""):
    return (HDR + struct.pack("<H", 0x6000) + struct.pack(">H", 14) + bytes([net, 1])
            + name.ljust(18, b"\0") + long_name.ljust(64, b"\0")
            + bytes([0x7F] * 4) + bytes([out, 0x7F, 0x7F, 0x7F]) + bytes([sub, 255, 0]))


def artpoll():
    return HDR + struct.pack("<H", 0x2000) + struct.pack(">H", 14) + bytes([0, 0])


class Gateway:
    def __init__(self, universe=0, extra=(), channels=24):
        self.master, slave = os.openpty()
        self.port = 16454 + os.getpid() % 1000
        args = [BIN, "-d", os.ttyname(slave), "-u", str(universe), "-b", "-c", str(channels),
                "-p", str(self.port)] + list(extra)
        self.proc = subprocess.Popen(args, stderr=subprocess.DEVNULL)
        os.close(slave)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.settimeout(1.0)
        self.buf = b""
        time.sleep(0.3)

    def send(self, payload):
        self.sock.sendto(payload, ("127.0.0.1", self.port))

    def read_for(self, seconds):
        end = time.time() + seconds
        while time.time() < end:
            r, _, _ = select.select([self.master], [], [], 0.05)
            if r:
                try:
                    self.buf += os.read(self.master, 4096)
                except OSError:  # EIO: the slave side is closed and the buffer is empty
                    return

    def frames(self, channels=24):
        """Split the byte stream into frames: 0x00 break, 0x00 start code, data."""
        size = 2 + channels
        out, data = [], self.buf
        i = 0
        while i + size <= len(data):
            out.append(data[i + 2:i + size])
            i += size
        return out

    def close(self):
        self.proc.terminate()
        self.proc.wait(timeout=5)
        os.close(self.master)
        self.sock.close()


class SharedMemory(unittest.TestCase):
    """-S with a regular file in place of /dev/mem."""

    def test_publishes_frames_and_blacks_out_on_exit(self):
        import tempfile
        port = 17454 + os.getpid() % 1000
        with tempfile.NamedTemporaryFile() as f:
            proc = subprocess.Popen([BIN, "-S", f.name, "-c", "24", "-p", str(port)],
                                    stderr=subprocess.DEVNULL)
            sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)

            def block():
                with open(f.name, "rb") as g:
                    raw = g.read()
                magic, seq, channels, received = struct.unpack_from("<IIII", raw)
                return magic, seq, channels, received, raw[16:16 + 512]

            try:
                time.sleep(0.3)
                self.assertEqual(block()[3], 0, "nothing received yet")
                sock.sendto(artdmx(1, bytes([9])), ("127.0.0.1", port))  # other universe
                sock.sendto(artdmx(0, bytes([1, 2, 3, 4])), ("127.0.0.1", port))
                time.sleep(0.2)
                magic, seq, channels, received, data = block()
                self.assertEqual(received, 1)
                self.assertEqual(magic, 0x31584D44)
                self.assertEqual(seq % 2, 0)
                self.assertEqual(channels, 24)
                self.assertEqual(data[:6], bytes([1, 2, 3, 4, 0, 0]))
            finally:
                proc.terminate()
                proc.wait(timeout=5)
                sock.close()
            self.assertEqual(block()[4], bytes(512))


class CoreHealth(unittest.TestCase):
    """/health with a regular file as /dev/mem: the second page is the status page."""

    def test_a_stalled_small_core_is_a_fault(self):
        import json
        import tempfile
        import urllib.error
        import urllib.request
        port = 17454 + os.getpid() % 1000
        web = 19454 + os.getpid() % 1000
        url = "http://127.0.0.1:%d/health" % web
        with tempfile.NamedTemporaryFile() as f:
            f.truncate(8192)

            def core(frames, state):
                with open(f.name, "r+b") as g:
                    g.seek(4096)
                    g.write(struct.pack("<IIII", frames, 0, 0, state))

            def health():
                try:
                    with urllib.request.urlopen(url, timeout=5) as r:
                        return r.status, json.load(r)
                except urllib.error.HTTPError as e:
                    return e.code, json.load(e)

            core(1, 2)
            proc = subprocess.Popen([BIN, "-S", f.name, "-p", str(port), "-w", str(web)],
                                    stderr=subprocess.DEVNULL)
            try:
                time.sleep(0.3)
                for n in range(2, 6):  # the counter moves
                    core(n, 2)
                    time.sleep(0.1)
                status, h = health()
                self.assertEqual((status, h["status"], h["output"]), (200, "idle", "small-core"))
                self.assertEqual((h["core"]["state"], h["core"]["moving"]), ("sending", True))
                core(6, 3)  # stuck on the UART
                time.sleep(0.1)  # the next frame
                status, h = health()
                self.assertEqual((status, h["status"], h["core"]["state"]), (503, "fault", "uart_stuck"))
                core(7, 2)
                time.sleep(0.1)
                self.assertEqual(health()[0], 200)
                time.sleep(3.3)  # the counter stands still
                status, h = health()
                self.assertEqual((status, h["status"], h["core"]["moving"]), (503, "fault", False))
            finally:
                proc.terminate()
                proc.wait(timeout=5)


class Tests(unittest.TestCase):
    def test_frame_carries_artdmx_data(self):
        g = Gateway()
        try:
            data = bytes(range(1, 11))
            g.send(artdmx(0, data))
            g.read_for(0.5)
            g.buf = b""
            g.read_for(0.5)
            frames = g.frames()
            self.assertTrue(frames, "no frames on the UART")
            self.assertEqual(frames[-1][:10], data)
            self.assertEqual(frames[-1][10:], bytes(14), "channels beyond the packet must be zero")
        finally:
            g.close()

    def test_other_universe_is_ignored(self):
        g = Gateway(universe=3)
        try:
            g.send(artdmx(0, b"\xff" * 24))
            g.read_for(0.4)
            g.buf = b""
            g.read_for(0.4)
            frames = g.frames()
            self.assertTrue(frames)
            self.assertEqual(frames[-1], bytes(24))
            g.send(artdmx(3, b"\x7f" * 24))
            g.read_for(0.3)
            g.buf = b""
            g.read_for(0.4)
            self.assertEqual(g.frames()[-1], b"\x7f" * 24)
        finally:
            g.close()

    def test_frame_rate(self):
        g = Gateway(extra=["-r", "20"])
        try:
            g.read_for(0.3)
            g.buf = b""
            g.read_for(2.0)
            n = len(g.frames())
            self.assertTrue(36 <= n <= 44, f"{n} frames in 2 s at 20 Hz")
        finally:
            g.close()

    def test_timeout_blackout(self):
        g = Gateway(extra=["-t", "1"])
        try:
            g.send(artdmx(0, b"\xaa" * 24))
            g.read_for(0.5)
            g.buf = b""
            g.read_for(0.4)
            self.assertEqual(g.frames()[-1], b"\xaa" * 24)
            g.read_for(1.6)
            g.buf = b""
            g.read_for(0.4)
            self.assertEqual(g.frames()[-1], bytes(24))
        finally:
            g.close()

    def test_blackout_on_exit(self):
        g = Gateway()
        try:
            g.send(artdmx(0, b"\x55" * 24))
            g.read_for(0.5)
            g.buf = b""
            g.proc.terminate()
            g.proc.wait(timeout=5)
            g.read_for(0.3)
            self.assertEqual(g.frames()[-1], bytes(24))
        finally:
            os.close(g.master)
            g.sock.close()

    def test_poll_reply(self):
        g = Gateway(universe=0x0123, extra=["-n", "stage-left"])
        try:
            g.send(artpoll())
            r = g.sock.recv(1024)
            self.assertEqual(len(r), 239)
            self.assertEqual(r[:8], HDR)
            self.assertEqual(struct.unpack("<H", r[8:10])[0], 0x2100)
            self.assertEqual(struct.unpack("<H", r[14:16])[0], g.port)
            self.assertEqual(r[26:36], b"stage-left")
            self.assertEqual((r[18], r[19], r[190]), (0x01, 0x2, 0x3))
            self.assertEqual(r[174], 0x80)
        finally:
            g.close()

    def test_artaddress_changes_universe_and_name_and_keeps_them(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            state = ["-s", os.path.join(d, "state")]
            g = Gateway(universe=0, extra=state)
            try:
                g.send(artaddress(net=0x81, sub=0x82, out=0x83, name=b"stage"))
                r = g.sock.recv(1024)
                self.assertEqual((r[18], r[19], r[190], r[23]), (1, 2, 3, 0xE0))
                self.assertEqual(r[26:32], b"stage\0")
                g.buf = b""
                g.send(artdmx(0, bytes([7] * 24)))
                g.send(artdmx(0x123, bytes([9] * 24)))
                g.read_for(0.5)
                self.assertEqual(g.frames()[-1], bytes([9] * 24))
            finally:
                g.close()
            g = Gateway(universe=0, extra=state)
            try:
                g.send(artpoll())
                r = g.sock.recv(1024)
                self.assertEqual((r[18], r[19], r[190]), (1, 2, 3))
                self.assertEqual(r[26:32], b"stage\0")
                g.send(artaddress(net=0, sub=0, out=0))
                r = g.sock.recv(1024)
                self.assertEqual((r[18], r[19], r[190]), (0, 0, 0))
            finally:
                g.close()

    def test_web_api_reads_and_changes_the_settings(self):
        import json
        import urllib.error
        import urllib.request
        port = 18454 + os.getpid() % 1000
        url = "http://127.0.0.1:%d/config" % port
        g = Gateway(universe=2, extra=["-w", str(port)])

        def put(body):
            request = urllib.request.Request(url, data=body, method="PUT")
            with urllib.request.urlopen(request, timeout=5) as r:
                return json.load(r)

        try:
            with urllib.request.urlopen(url, timeout=5) as r:
                self.assertEqual(json.load(r)["universe"], 2)
            self.assertEqual(put(b"universe=3&name=web")["name"], "web")
            g.send(artdmx(3, bytes([5] * 24)))
            g.read_for(0.5)
            self.assertEqual(g.frames()[-1], bytes([5] * 24))
            self.assertEqual(put(b"reset=1")["universe"], 2)
            with self.assertRaises(urllib.error.HTTPError) as refused:
                put(b"universe=40000")
            self.assertEqual(refused.exception.code, 400)
        finally:
            g.close()

    def test_health_follows_artnet(self):
        import json
        import urllib.request
        port = 18454 + os.getpid() % 1000
        url = "http://127.0.0.1:%d/health" % port
        g = Gateway(extra=["-w", str(port), "-t", "1"])

        def health():
            with urllib.request.urlopen(url, timeout=5) as r:
                return json.load(r)

        try:
            h = health()
            self.assertEqual((h["status"], h["output"], h["last_artdmx_ms"]), ("idle", "uart", None))
            self.assertNotIn("core", h)

            def report():
                g.send(artpoll())
                return g.sock.recv(1024)[108:172].split(b"\0")[0]

            self.assertEqual(report(), b"#0001 [0000] OK, no ArtDmx")
            g.send(artdmx(1, bytes([5])))  # another universe is not ours
            g.send(artdmx(0, bytes([5] * 24)))
            time.sleep(0.2)
            h = health()
            self.assertEqual((h["status"], h["receiving"], h["artdmx_packets"]), ("ok", True, 1))
            self.assertEqual(report(), b"#0001 [0001] OK")
            time.sleep(1.3)  # longer than -t
            h = health()
            self.assertEqual((h["status"], h["receiving"]), ("idle", False))
            self.assertGreater(h["last_artdmx_ms"], 1000)
        finally:
            g.close()

    def test_rejects_bad_options(self):
        self.assertEqual(subprocess.run([BIN, "-r", "100"], capture_output=True).returncode, 2)
        self.assertEqual(subprocess.run([BIN, "-B", "50"], capture_output=True).returncode, 2)


if __name__ == "__main__":
    sys.exit(unittest.main(verbosity=2))
