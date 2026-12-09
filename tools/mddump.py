#!/usr/bin/env python3
"""Dump .NET metadata (types, methods, fields, refs) from a PE/CLI assembly.

Usage:
  mddump.py <assembly> [asm|types|methods|fields|refs|all] [--filter REGEX]
"""
import argparse
import re
import sys

import dnfile


def full_name(td):
    ns = td.TypeNamespace or ""
    return f"{ns}.{td.TypeName}" if ns else td.TypeName


def rid(ref):
    """Row index of a metadata list reference (int-like or lazy list)."""
    if not ref:
        return None
    if hasattr(ref, "row_index"):
        return ref.row_index
    if isinstance(ref, list) and ref:
        return getattr(ref[0], "row_index", None)
    return None


def ownership(md):
    """Map 1-based MethodDef/Field index -> declaring TypeDef row."""
    types = md.TypeDef.rows
    m_own = {}
    f_own = {}
    for i, td in enumerate(types):
        nxt = types[i + 1] if i + 1 < len(types) else None
        m_start = rid(td.MethodList) or (len(md.MethodDef.rows) + 1)
        m_end = (rid(nxt.MethodList) if nxt else None) or (len(md.MethodDef.rows) + 1)
        for r in range(m_start, m_end):
            m_own[r] = td
        f_start = rid(td.FieldList) or (len(md.Field.rows) + 1)
        f_end = (rid(nxt.FieldList) if nxt else None) or (len(md.Field.rows) + 1)
        for r in range(f_start, f_end):
            f_own[r] = td
    return m_own, f_own


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("path")
    ap.add_argument("what", nargs="?", default="all",
                    choices=["asm", "types", "methods", "fields", "refs", "all"])
    ap.add_argument("--filter", default=None)
    args = ap.parse_args()

    pe = dnfile.dnPE(args.path)
    if not pe.net or not pe.net.mdtables:
        print("not a .NET assembly", file=sys.stderr)
        return 2
    md = pe.net.mdtables
    pat = re.compile(args.filter, re.I) if args.filter else None

    def keep(name):
        return pat is None or pat.search(name)

    a = md.Assembly.rows[0] if md.Assembly and md.Assembly.rows else None
    if args.what in ("asm", "all") and a:
        print(f"# assembly {a.Name} {a.MajorVersion}.{a.MinorVersion}."
              f"{a.BuildNumber}.{a.RevisionNumber}")
        for ar in (md.AssemblyRef.rows if md.AssemblyRef else []):
            print(f"# ref {ar.Name} {ar.MajorVersion}.{ar.MinorVersion}."
                  f"{ar.BuildNumber}.{ar.RevisionNumber}")

    m_own, f_own = ownership(md)

    if args.what in ("types", "all"):
        print("# types")
        for td in md.TypeDef.rows:
            n = full_name(td)
            if keep(n):
                print(f"T {n}")

    if args.what in ("methods", "all"):
        print("# methods")
        for idx, m in enumerate(md.MethodDef.rows, start=1):
            owner = full_name(m_own[idx]) if idx in m_own else "?"
            n = f"{owner}::{m.Name}"
            if keep(n):
                print(f"M {n}")

    if args.what in ("fields", "all"):
        print("# fields")
        for idx, f in enumerate(md.Field.rows, start=1):
            owner = full_name(f_own[idx]) if idx in f_own else "?"
            n = f"{owner}::{f.Name}"
            if keep(n):
                print(f"F {n}")

    if args.what == "refs":
        print("# member refs")
        for mr in md.MemberRef.rows:
            owner = "?"
            try:
                if mr.Class and mr.Class.row:
                    owner = full_name(mr.Class.row)
            except Exception:
                owner = "?"
            n = f"{owner}::{mr.Name}"
            if keep(n):
                print(f"R {n}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
