#!/usr/bin/env python3
"""
ga102-tpc-probe : parse_loader_log.py

READ-ONLY. Parses an existing nv-uefi-unlocker loader.log into probe_scan.csv.
It does NOT touch hardware, open any device, or write any MMIO. It only reads a
text log the loader already produced and re-shapes it into a table.

Extracts every register read the loader emits:
  SAMPLE <name> 0x<off> = 0x<val> [<tag>]
  AUTH-SCAN <blk> +0x<off> <name> gsp=0x<v>[<tag>] sec2=0x<v>[<tag>]
  PLMSCAN <win> off=0x<off> value=0x<val>                (itemised - FUSE window only today)
  PLMSCAN <win> range=... readable=N plm_candidates=N badf5040=N badf1100=N   (summary)
  ADA_GATE <name> addr=0x<off> value=0x<val> open_bit=<bool>
  RESENSE-REGS SECURE_FUSE_RESENSE_DISABLE(0x821058)=0x.. XV2CLK_RETIME_DISABLE(0x821064)=0x..

Usage:
  python3 parse_loader_log.py loader.log [--boot-id 20270101-2237] [--out probe_scan.csv]
"""
import argparse, csv, json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)   # so `import pri_ring` works whatever the CWD (PowerShell)
import pri_ring            # PRI-ring (0x124054+0x800*g) decode, shared regexes

def load_badf(path=None):
    path = path or os.path.join(HERE, "badf_codes.json")
    with open(path, encoding="utf-8") as f:
        return json.load(f)

def read_text(path):
    """Read a log whatever PowerShell used to write it. `>` on Windows PowerShell 5.1
    produces UTF-16LE, not UTF-8 - decoding that as UTF-8 gives charabia and the
    regexes match nothing. Sniff the BOM and decode accordingly; plain UTF-8 too."""
    with open(path, "rb") as fb:
        raw = fb.read()
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        enc = "utf-16"
    elif raw[:3] == b"\xef\xbb\xbf":
        enc = "utf-8-sig"
    else:
        enc = "utf-8"
    return raw.decode(enc, errors="replace")

def classify(value_hex, badf, group=""):
    """Return (is_badf, error_code) for a 0x-prefixed 32-bit value string.
    `group` disambiguates 0xffffffff: on a PLM/gate register it means 'fully open',
    NOT bus loss. Genuine absent reads on this GPU come back as 0xbadf11xx, not all-ones,
    so we never assert bus-loss from all-ones alone."""
    v = value_hex.lower()
    if not v.startswith("0x"):
        v = "0x" + v
    try:
        iv = int(v, 16)
    except ValueError:
        return (False, "parse-error")
    if (iv & 0xfff00000) == 0xbad00000:
        key = "0x%08x" % iv
        exact = badf.get("exact", {})
        if key in exact:
            return (True, exact[key]["meaning"])
        cls = badf.get("class_by_second_nibble", {})
        classkey = "0x%08x" % (iv & 0xffff0000)
        return (True, cls.get(classkey, "badf (unrecognised class)"))
    if iv == 0xffffffff:
        is_plm = group.startswith(("PLMSCAN", "ADA_GATE", "RESENSE"))
        return (False, "PLM open (all bits set)" if is_plm else "")
    return (False, "")

TS = re.compile(r"^\[\s*(\d+)ms\]")

RE_SAMPLE   = re.compile(r"SAMPLE\s+(.+?)\s+0x([0-9a-fA-F]+)\s*=\s*0x([0-9a-fA-F]+)\s*\[([^\]]+)\]")
RE_PMC      = re.compile(r"SAMPLE\s+PMC_BOOT_0\s+chip-id\s*=\s*0x([0-9a-fA-F]+)")  # PMC_BOOT_0 = offset 0x0, printed without an offset token
RE_AUTH     = re.compile(r"AUTH-SCAN\s+(\S+)\s+\+0x([0-9a-fA-F]+)\s+(\S+)\s+gsp=0x([0-9a-fA-F]+)\[(\w+)\]\s+sec2=0x([0-9a-fA-F]+)\[(\w+)\]")
RE_PLM_ITEM = re.compile(r"PLMSCAN\s+(\w+)\s+off=0x([0-9a-fA-F]+)\s+value=0x([0-9a-fA-F]+)")
RE_PLM_SUM  = re.compile(r"PLMSCAN\s+(\w+)\s+range=0x([0-9a-fA-F]+)\.\.0x([0-9a-fA-F]+)\s+readable=(\d+)\s+plm_candidates=(\d+)\s+badf5040=(\d+)\s+badf1100=(\d+)")
RE_GATE     = re.compile(r"ADA_GATE\s+(\S+)\s+addr=0x([0-9a-fA-F]+)\s+value=0x([0-9a-fA-F]+)\s+open_bit=(\w+)")
RE_RESREG   = re.compile(r"(\w+)\(0x([0-9a-fA-F]+)\)=0x([0-9a-fA-F]+)")
# GA10X-RESENSE is the heavy-secure PROBE read (blinded to 0 when the tx touched a controller);
# captured separately so the report can contrast it with the authoritative read-only RESENSE-REGS.
RE_GARESENSE = re.compile(r"GA10X-RESENSE\s+SECURE_FUSE_RESENSE_DISABLE\(0x([0-9a-fA-F]+)\)=0x([0-9a-fA-F]+)")
RE_ACTIVE   = re.compile(r"active_tpcs=(\d+)->(\d+)\s+active_sms=(\d+)->(\d+)")

def ts_us(line):
    m = TS.search(line)
    return int(m.group(1)) * 1000 if m else ""   # boot-relative ms -> us; per-read latency is NOT in the log

def parse(path, boot_id, badf):
    rows = []          # per-offset reads
    summaries = []     # window summary counts
    context = {}       # non-offset facts the report needs (active_sms, etc.)
    def add(group, name, off, val, **extra):
        is_badf, err = classify(val, badf, group)
        row = {
            "boot_id": boot_id, "timestamp_us": extra.get("ts", ""),
            "group": group, "name": name,
            "offset": "0x%06x" % int(off, 16),
            "value": "0x%08x" % int(val, 16),
            "error_code": err, "is_badf": int(is_badf),
            "open_bit": extra.get("open_bit", ""),
            "gsp_value": extra.get("gsp", ""),
            "latency_us": "",   # not measured by the loader today (see README LOADER-DELTA #2)
        }
        rows.append(row)

    for line in read_text(path).splitlines():
            ts = ts_us(line)
            m = RE_PMC.search(line)
            if m:
                add("SAMPLE", "PMC_BOOT_0 chip-id", "0", m.group(1), ts=ts)
                continue
            m = RE_SAMPLE.search(line)
            if m:
                name, off, val, tag = m.groups()
                add("SAMPLE", name.strip(), off, val, ts=ts)
                continue
            m = RE_AUTH.search(line)
            if m:
                blk, off, name, gsp, gtag, sec2, stag = m.groups()
                add("AUTH-SCAN:%s" % blk, name, off, sec2, ts=ts, gsp="0x%08x" % int(gsp, 16))
                continue
            m = RE_PLM_ITEM.search(line)
            if m:
                win, off, val = m.groups()
                add("PLMSCAN:%s" % win, "", off, val, ts=ts)
                continue
            m = RE_GATE.search(line)
            if m:
                name, off, val, openbit = m.groups()
                add("ADA_GATE", name, off, val, ts=ts, open_bit=openbit)
                continue
            m = RE_PLM_SUM.search(line)
            if m:
                win, lo, hi, readable, cand, b5040, b1100 = m.groups()
                total = (int(hi, 16) - int(lo, 16)) // 4 + 1
                summaries.append({
                    "boot_id": boot_id, "window": win,
                    "range": "0x%s..0x%s" % (lo.lower(), hi.lower()),
                    "words_total": total, "readable": int(readable),
                    "plm_candidates": int(cand), "badf5040": int(b5040),
                    "badf1100": int(b1100),
                    "itemised": "no",  # set to yes once the loader dumps off=/value= for this window
                    "other": total - int(readable) - int(b5040) - int(b1100),
                })
                continue
            m = RE_ACTIVE.search(line)
            if m and "active_sms" not in context:
                context["active_tpcs"] = "%s->%s" % (m.group(1), m.group(2))
                context["active_sms"] = "%s->%s" % (m.group(3), m.group(4))
                continue
            # PRI-ring cross-check verdict line (PR #638). Store in context; not a per-offset read.
            if "PRI_RING_TPC_CHECK" in line or "PPRIV_GPC_TPC_CHECK" in line:
                chk = pri_ring.parse_priring_check(line)
                if chk:
                    context["pri_ring_check"] = chk["verdict"]
                    context["pri_ring_check_detail"] = chk["detail"]
                continue
            # PRI-ring physical-GPC TPC counts (0x124054+0x800*g): one row per GPC, group=pri-ring.
            if "PRI_RING_TPC" in line or "PPRIV_GPC_TPC" in line:
                parsed = pri_ring.parse_priring_line(line)
                if parsed:
                    _base, _stride, gpcs = parsed
                    for d in gpcs:
                        add("pri-ring", d["name"], d["offset"], d["value"], ts=ts)
                    continue
            if "GA10X-RESENSE" in line:
                m = RE_GARESENSE.search(line)
                if m:
                    off, val = m.groups()
                    add("GA10X-RESENSE-PROBE", "SECURE_FUSE_RESENSE_DISABLE", off, val, ts=ts)
                continue
            if "RESENSE-REGS" in line:
                for name, off, val in RE_RESREG.findall(line):
                    add("RESENSE-REGS", name, off, val, ts=ts)
    # a window is 'itemised' iff we captured per-offset (off=/value=) rows for it
    itemised_wins = {r["group"].split(":", 1)[1] for r in rows if r["group"].startswith("PLMSCAN:")}
    for s in summaries:
        s["itemised"] = "yes" if s["window"] in itemised_wins else "no"
    return rows, summaries, context

SCAN_COLS = ["boot_id", "timestamp_us", "group", "name", "offset", "value",
             "error_code", "is_badf", "open_bit", "gsp_value", "latency_us"]
SUM_COLS  = ["boot_id", "window", "range", "words_total", "readable",
             "plm_candidates", "badf5040", "badf1100", "other", "itemised"]

def main():
    ap = argparse.ArgumentParser(description="Parse a loader.log into probe_scan.csv (read-only).")
    ap.add_argument("log")
    ap.add_argument("--boot-id", default=None, help="defaults to the log filename stem")
    ap.add_argument("--out", default="probe_scan.csv")
    ap.add_argument("--summary-out", default="probe_windows.csv")
    ap.add_argument("--badf", default=None)
    a = ap.parse_args()
    boot_id = a.boot_id or os.path.splitext(os.path.basename(a.log))[0]
    rows, summaries, context = parse(a.log, boot_id, load_badf(a.badf))
    with open(a.out, "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=SCAN_COLS); w.writeheader(); w.writerows(rows)
    with open(a.summary_out, "w", newline="", encoding="utf-8") as f:
        w = csv.DictWriter(f, fieldnames=SUM_COLS); w.writeheader(); w.writerows(summaries)
    context["boot_id"] = boot_id
    with open(os.path.splitext(a.out)[0] + "_context.json", "w", encoding="utf-8") as f:
        json.dump(context, f, indent=2)
    nb = sum(r["is_badf"] for r in rows)
    print("boot_id=%s  reads=%d  badf=%d  windows=%d" % (boot_id, len(rows), nb, len(summaries)))
    print("wrote %s and %s" % (a.out, a.summary_out))
    for s in summaries:
        flag = "" if s["itemised"] == "yes" else "  <-- SUMMARY ONLY, not itemised"
        print("  %-16s %s readable=%d badf5040=%d%s" % (s["window"], s["range"], s["readable"], s["badf5040"], flag))

if __name__ == "__main__":
    main()
