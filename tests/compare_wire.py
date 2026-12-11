#!/usr/bin/env python3
"""Compare oracle-vs-Rust login/search wire captures (T23).

Usage: compare_wire.py <oracle-capture.json> <rust-capture.json>

Captures are produced by tests/mock_ed2k_server.py. The first
LoginRequest (0x01) and the first SearchRequest (0x16) of each side are
compared:

* search: raw frame (protocol + length + command + payload) must be
  identical byte for byte.
* login: parsed by tags. Volatile fields are normalized first: the
  16-byte user hash, tag 1 (user name) and tag 251 (version). Every
  other field (user id, TCP port and the remaining tags, including
  their values) must match exactly.

Exits 0 on parity, 1 with a diff on stderr otherwise.
"""

import json
import struct
import sys

VOLATILE_TAGS = {1: "<user-name>", 251: "<version>"}


def load_packets(path):
    with open(path) as handle:
        data = json.load(handle)
    return [packet for packet in data["packets"] if "cmd" in packet]


def first(packets, command, name):
    for packet in packets:
        if packet["cmd"] == command:
            return packet
    raise SystemExit(f"compare_wire: no such packet in capture: {name}")


def read_tags(payload, offset, count):
    tags = []
    for _ in range(count):
        type_code = payload[offset]
        id_len = struct.unpack_from("<H", payload, offset + 1)[0]
        offset += 3
        if id_len == 0:
            tag_id = None
        elif id_len == 1:
            tag_id = payload[offset]
            offset += 1
        else:
            tag_id = payload[offset : offset + id_len].decode("utf-8", "replace")
            offset += id_len
        if type_code == 0x01:  # hash
            value = payload[offset : offset + 16].hex()
            offset += 16
        elif type_code == 0x02:  # string
            size = struct.unpack_from("<H", payload, offset)[0]
            offset += 2
            value = payload[offset : offset + size].decode("utf-8", "replace")
            offset += size
        elif type_code == 0x03:  # uint32
            value = struct.unpack_from("<I", payload, offset)[0]
            offset += 4
        elif type_code == 0x04:  # float32
            value = struct.unpack_from("<f", payload, offset)[0]
            offset += 4
        elif type_code == 0x05:  # bool
            value = payload[offset] != 0
            offset += 1
        elif type_code == 0x06:  # bool array
            size = struct.unpack_from("<H", payload, offset)[0]
            offset += 2
            value = [byte != 0 for byte in payload[offset : offset + size]]
            offset += size
        elif type_code == 0x07:  # blob
            size = struct.unpack_from("<I", payload, offset)[0]
            offset += 4
            value = payload[offset : offset + size].hex()
            offset += size
        elif type_code == 0x08:  # uint16
            value = struct.unpack_from("<H", payload, offset)[0]
            offset += 2
        elif type_code == 0x09:  # uint8
            value = payload[offset]
            offset += 1
        else:
            raise SystemExit(f"compare_wire: unknown tag type 0x{type_code:02x}")
        if tag_id in VOLATILE_TAGS:
            value = VOLATILE_TAGS[tag_id]
        tags.append((tag_id, type_code, value))
    return tags, offset


def normalize_login(packet):
    payload = bytes.fromhex(packet["payload_hex"])
    if len(payload) < 26:
        raise SystemExit("compare_wire: login payload too short")
    user_id, tcp_port, tag_count = struct.unpack_from("<IHI", payload, 16)
    tags, offset = read_tags(payload, 26, tag_count)
    if offset != len(payload):
        raise SystemExit("compare_wire: login payload has trailing bytes")
    return {
        # Volatile user hash (16 bytes at offset 0) is normalized away.
        "user_hash": "<user-hash>",
        "user_id": user_id,
        "tcp_port": tcp_port,
        "tags": tags,
    }


def fail(message, oracle, rust):
    print(f"compare_wire: {message}", file=sys.stderr)
    print(f"  oracle: {oracle}", file=sys.stderr)
    print(f"  rust:   {rust}", file=sys.stderr)
    return 1


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    oracle_packets = load_packets(argv[1])
    rust_packets = load_packets(argv[2])

    # Search: byte-for-byte identical raw frames.
    oracle_search = first(oracle_packets, 0x16, "oracle SearchRequest")
    rust_search = first(rust_packets, 0x16, "rust SearchRequest")
    if oracle_search["raw_hex"] != rust_search["raw_hex"]:
        return fail(
            "search request differs byte for byte",
            oracle_search["raw_hex"],
            rust_search["raw_hex"],
        )

    # Login: tag-by-tag after normalizing volatile fields.
    oracle_login = normalize_login(first(oracle_packets, 0x01, "oracle LoginRequest"))
    rust_login = normalize_login(first(rust_packets, 0x01, "rust LoginRequest"))
    if oracle_login != rust_login:
        return fail("login differs (volatile fields normalized)", oracle_login, rust_login)

    print(f"compare_wire: search ok ({oracle_search['raw_hex']})")
    print(f"compare_wire: login ok (normalized: {oracle_login})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
