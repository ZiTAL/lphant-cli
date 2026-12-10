#!/usr/bin/env python3
"""Structural fixups for the decompiled 3.51 kernel.

Applied after deobfuscate fastrename. These are the parts the decompiler could
not express: explicit interface accessors, lost .override directives and a few
accessibility/abstract-member gaps.
"""
import sys

src = open(sys.argv[1], encoding="utf-8").read()


def rep(old: str, new: str) -> None:
    global src
    if old not in src:
        raise SystemExit("pattern not found:\n" + old[:240])
    src = src.replace(old, new, 1)


# 1. b9: private nested structs used by internal fields.
src = src.replace("\tprivate struct ", "\tinternal struct ")

# 2. ILSpy emitted explicit accessor methods instead of interface properties.
def accessor(iface: str, ret: str, prop: str, body: str) -> None:
    old = (
        f"\t{ret} {iface}.get_{prop}()\n"
        "\t{\n"
        f"\t\t//ILSpy generated this explicit interface implementation from .override directive in {body}\n"
        f"\t\treturn this.{body}();\n"
        "\t}\n"
    )
    new = (
        f"\t{ret} {iface}.{prop}\n"
        "\t{\n"
        "\t\tget\n"
        "\t\t{\n"
        f"\t\t\t//ILSpy generated this explicit interface implementation from .override directive in {body}\n"
        f"\t\t\treturn this.{body}();\n"
        "\t\t}\n"
        "\t}\n"
    )
    rep(old, new)


accessor("IAsyncResult", "bool", "IsCompleted", "f")
accessor("IAsyncResult", "bool", "CompletedSynchronously", "h")
accessor("IAsyncResult", "WaitHandle", "AsyncWaitHandle", "a")
accessor("IAsyncResult", "object", "AsyncState", "c")

accessor("ICryptoTransform", "bool", "CanReuseTransform", "h")
accessor("ICryptoTransform", "bool", "CanTransformMultipleBlocks", "a")
accessor("ICryptoTransform", "int", "InputBlockSize", "g")
accessor("ICryptoTransform", "int", "OutputBlockSize", "c")

# 3. dj also misses the abstract SymmetricAlgorithm members.
rep(
    "\tpublic dj()\n"
    "\t{\n"
    "\t\tthis.m_b = new byte[256];\n"
    "\t\tthis.m_e = false;\n"
    "\t}\n",
    "\tpublic dj()\n"
    "\t{\n"
    "\t\tthis.m_b = new byte[256];\n"
    "\t\tthis.m_e = false;\n"
    "\t}\n"
    "\n"
    "\tpublic override ICryptoTransform CreateEncryptor(byte[] rgbKey, byte[] rgbIV)\n"
    "\t{\n"
    "\t\treturn a(rgbKey, rgbIV);\n"
    "\t}\n"
    "\n"
    "\tpublic override ICryptoTransform CreateDecryptor(byte[] rgbKey, byte[] rgbIV)\n"
    "\t{\n"
    "\t\treturn b(rgbKey, rgbIV);\n"
    "\t}\n"
    "\n"
    "\tpublic override void GenerateIV()\n"
    "\t{\n"
    "\t\tb();\n"
    "\t}\n"
    "\n"
    "\tpublic override void GenerateKey()\n"
    "\t{\n"
    "\t\td();\n"
    "\t}\n",
)

# 4. fu: restore the .override directives for IServerChannelSinkProvider.
rep(
    "\t[SpecialName]\n"
    "\tpublic void a(TypeFilterLevel A_0)\n"
    "\t{\n"
    "\t\td = A_0;\n"
    "\t}\n"
    "}\n",
    "\t[SpecialName]\n"
    "\tpublic void a(TypeFilterLevel A_0)\n"
    "\t{\n"
    "\t\td = A_0;\n"
    "\t}\n"
    "\n"
    "\tIServerChannelSinkProvider IServerChannelSinkProvider.Next\n"
    "\t{\n"
    "\t\tget\n"
    "\t\t{\n"
    "\t\t\treturn a();\n"
    "\t\t}\n"
    "\t\tset\n"
    "\t\t{\n"
    "\t\t\ta(value);\n"
    "\t\t}\n"
    "\t}\n"
    "\n"
    "\tIServerChannelSink IServerChannelSinkProvider.CreateSink(IChannelReceiver A_0)\n"
    "\t{\n"
    "\t\treturn a(A_0);\n"
    "\t}\n"
    "\n"
    "\tvoid IServerChannelSinkProvider.GetChannelData(IChannelDataStore A_0)\n"
    "\t{\n"
    "\t\ta(A_0);\n"
    "\t}\n"
    "}\n",
)

# 5. ko: restore the .override directives for IServerChannelSink.
rep(
    "\t\treturn false;\n"
    "\t}\n"
    "}\n"
    "internal class hz\n",
    "\t\treturn false;\n"
    "\t}\n"
    "\n"
    "\tIServerChannelSink IServerChannelSink.NextChannelSink\n"
    "\t{\n"
    "\t\tget\n"
    "\t\t{\n"
    "\t\t\treturn a();\n"
    "\t\t}\n"
    "\t}\n"
    "\n"
    "\tServerProcessing IServerChannelSink.ProcessMessage(IServerChannelSinkStack A_0, IMessage A_1, "
    "ITransportHeaders A_2, Stream A_3, out IMessage A_4, out ITransportHeaders A_5, out Stream A_6)\n"
    "\t{\n"
    "\t\treturn a(A_0, A_1, A_2, A_3, out A_4, out A_5, out A_6);\n"
    "\t}\n"
    "\n"
    "\tvoid IServerChannelSink.AsyncProcessResponse(IServerResponseChannelSinkStack A_0, object A_1, "
    "IMessage A_2, ITransportHeaders A_3, Stream A_4)\n"
    "\t{\n"
    "\t\ta(A_0, A_1, A_2, A_3, A_4);\n"
    "\t}\n"
    "\n"
    "\tStream IServerChannelSink.GetResponseStream(IServerResponseChannelSinkStack A_0, object A_1, "
    "IMessage A_2, ITransportHeaders A_3)\n"
    "\t{\n"
    "\t\treturn a(A_0, A_1, A_2, A_3);\n"
    "\t}\n"
    "}\n"
    "internal class hz\n",
)

# 6. ku: a3.a() is not virtual.
rep(
    "\t[SpecialName]\n"
    "\tpublic override string a()\n"
    "\t{\n"
    '\t\treturn "1.2.840.113549.1.3";\n'
    "\t}\n",
    "\t[SpecialName]\n"
    "\tpublic new string a()\n"
    "\t{\n"
    '\t\treturn "1.2.840.113549.1.3";\n'
    "\t}\n",
)

# 7. Re-implementing f8 from a derived class requires listing it again.
for cls in (
    "internal new class T_a_16021 : jg",
    "internal new class T_b_176441 : jg",
    "internal new class T_c_200651 : jg",
    "internal new class T_a_961965 : jg",
    "internal new class T_c_978640 : jg",
):
    rep(cls + "\n", cls + ", f8\n")

# id also derives from jg, but re-listing f8 together with IEnumerable makes
# the compiler collapse a lot of `a`/`b` lookups. Rename its explicit impl
# instead; the inherited jg.f8.a() dispatches to the overridden e() anyway.
id_start = src.index("internal class id : jg, IEnumerable\n")
id_pos = src.index("\tstring f8.a()", id_start)
src = src[:id_pos] + "\tprivate string zz_f8_a()" + src[id_pos + len("\tstring f8.a()"):]

# 8. kk.e subclasses: satisfy the abstract e.a() instead of re-implementing f8.
src = src.replace("\t\t\tstring f8.a()", "\t\t\tpublic override string a()")

# 9. Restore explicit interface implementations whose public methods were
#    renamed to `meth_*`.
rep(
    "\t}\n\n\tpublic class T_d_55510 : Exception\n",
    "\t\tvoid bd.T_a_51341.a(bd.i A_0)\n\t\t{\n\t\t\tmeth_a(A_0);\n\t\t}\n\n"
    "\t\tvoid bd.T_a_51341.a(int A_0)\n\t\t{\n\t\t\tmeth_a(A_0);\n\t\t}\n\n"
    "\t\tvoid bd.T_a_51341.a(string A_0)\n\t\t{\n\t\t\tmeth_a(A_0);\n\t\t}\n\n"
    "\t\tstring bd.i.b(string A_0)\n\t\t{\n\t\t\treturn meth_b(A_0);\n\t\t}\n"
    "\t}\n\n\tpublic class T_d_55510 : Exception\n",
)

rep(
    "\tpublic DateTime meth_a()\n",
    "\tvoid i0.a(string A_0, string A_1, string A_2, string A_3, al A_4)\n"
    "\t{\n\t\tmeth_a(A_0, A_1, A_2, A_3, A_4);\n\t}\n\n"
    "\tDateTime i0.a()\n\t{\n\t\treturn meth_a();\n\t}\n\n"
    "\tpublic DateTime meth_a()\n",
)

rep(
    "\t\t\tpublic void meth_b(bool A_0)\n\t\t\t{\n\t\t\t}\n",
    "\t\t\tpublic void meth_b(bool A_0)\n\t\t\t{\n\t\t\t}\n\n"
    "\t\t\tvoid f8.b(bool A_0)\n\t\t\t{\n\t\t\t\tmeth_b(A_0);\n\t\t\t}\n",
)

open(sys.argv[2], "w", encoding="utf-8").write(src)
print("fixups applied ->", sys.argv[2])
