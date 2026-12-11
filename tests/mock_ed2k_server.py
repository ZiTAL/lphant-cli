#!/usr/bin/env python3
"""Local mock eDonkey server for the T23 login/search differential.

Modes:
  mock_ed2k_server.py <capture.json> <timeout-seconds>
      Bind 127.0.0.1 on an ephemeral port, print ``PORT <port>`` and serve
      packets until the timeout or until killed. Every packet received is
      appended to the capture file (JSON: protocol, command, length and
      raw-hex frame) and flushed atomically after each packet, so the
      capture survives the process being killed once the client exits.

      Replies: LoginRequest (0x01) -> ServerIdent (0x41) + IDChange
      (0x40); GetServerList (0x14) -> empty ServerList (0x32);
      SearchRequest (0x16) -> one SearchResult (0x33) plus an empty
      terminator; GetSources (0x19) -> FoundSources (0x42) with no
      sources. Anything else (e.g. OfferFiles 0x15) is only recorded.

  mock_ed2k_server.py --write-server-met <path> <port>
      Write a one-server ``server.met`` pointing at 127.0.0.1:<port>.
"""

import json
import os
import socket
import struct
import sys
import time

HEADER = struct.Struct("<BI")  # protocol byte + length (command + payload)


def send_packet(conn, command, payload):
    frame = HEADER.pack(0xE3, len(payload) + 1) + bytes([command]) + payload
    conn.sendall(frame)


def read_exact(conn, count):
    data = b""
    while len(data) < count:
        chunk = conn.recv(count - len(data))
        if not chunk:
            raise EOFError("connection closed")
        data += chunk
    return data


def server_ident(name=b"MockServer", description=b"mock"):
    payload = b"\x00" * 30
    payload += struct.pack("<H", len(name)) + name
    payload += b"\x00" * 4
    payload += struct.pack("<H", len(description)) + description
    return payload


def id_change():
    # ID 127.0.0.1 (its little-endian bytes are the dotted address), no
    # TCP flags, main port 4662.
    return struct.pack("<III", 0x0100007F, 0, 4662)


def search_result():
    payload = struct.pack("<I", 1)
    payload += bytes([0xCC] * 16)
    payload += bytes([127, 0, 0, 1])
    payload += struct.pack("<H", 5000)
    payload += struct.pack("<I", 2)
    # Tag 1 (name): string "mock.bin".
    payload += bytes([0x02]) + struct.pack("<H", 1) + bytes([1])
    payload += struct.pack("<H", 8) + b"mock.bin"
    # Tag 2 (size): uint32 1234.
    payload += bytes([0x03]) + struct.pack("<H", 1) + bytes([2])
    payload += struct.pack("<I", 1234)
    return payload


def write_server_met(path, port):
    data = bytes([0xE0]) + struct.pack("<I", 1)
    data += bytes([127, 0, 0, 1]) + struct.pack("<H", port)
    data += struct.pack("<I", 1)
    # Tag 1 (name): string "Mock".
    data += bytes([0x02]) + struct.pack("<H", 1) + bytes([1])
    data += struct.pack("<H", 4) + b"Mock"
    with open(path, "wb") as handle:
        handle.write(data)


class Capture:
    def __init__(self, path, port):
        self.path = path
        self.port = port
        self.packets = []

    def record(self, packet):
        self.packets.append(packet)
        self.flush()

    def flush(self):
        tmp = self.path + ".tmp"
        with open(tmp, "w") as handle:
            json.dump({"port": self.port, "packets": self.packets}, handle)
        os.replace(tmp, self.path)


def handle(conn, conn_index, capture, deadline):
    conn.settimeout(15.0)
    while time.time() < deadline:
        try:
            header = read_exact(conn, 6)
        except (socket.timeout, TimeoutError):
            return
        except (EOFError, ConnectionResetError, BrokenPipeError):
            return
        protocol, length = HEADER.unpack(header[:5])
        command = header[5]
        try:
            payload = read_exact(conn, length - 1) if length >= 1 else b""
        except (socket.timeout, TimeoutError, EOFError, OSError):
            return
        capture.record(
            {
                "conn": conn_index,
                "proto": protocol,
                "cmd": command,
                "len": length,
                "payload_hex": payload.hex(),
                "raw_hex": (header + payload).hex(),
            }
        )
        print(f"PACKET conn={conn_index} cmd=0x{command:02x} len={length}", flush=True)
        if command == 0x01:  # LoginRequest
            send_packet(conn, 0x41, server_ident())
            send_packet(conn, 0x40, id_change())
        elif command == 0x14:  # GetServerList
            send_packet(conn, 0x32, bytes([0]))
        elif command == 0x16:  # SearchRequest
            send_packet(conn, 0x33, search_result())
            send_packet(conn, 0x33, struct.pack("<I", 0))
        elif command == 0x19:  # GetSources
            send_packet(conn, 0x42, payload[:16] + bytes([0]))


def serve(capture_path, timeout):
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(("127.0.0.1", 0))
    server.listen(5)
    port = server.getsockname()[1]
    capture = Capture(capture_path, port)
    capture.flush()
    print(f"PORT {port}", flush=True)
    server.settimeout(timeout)
    deadline = time.time() + timeout
    conn_index = 0
    try:
        while time.time() < deadline:
            try:
                conn, _addr = server.accept()
            except (socket.timeout, TimeoutError):
                break
            conn_index += 1
            print(f"ACCEPT {conn_index}", flush=True)
            try:
                handle(conn, conn_index, capture, deadline)
            except (ConnectionResetError, BrokenPipeError, EOFError, OSError):
                pass
            finally:
                conn.close()
    finally:
        server.close()


def main(argv):
    if len(argv) == 4 and argv[1] == "--write-server-met":
        write_server_met(argv[2], int(argv[3]))
        return 0
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    serve(argv[1], float(argv[2]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
