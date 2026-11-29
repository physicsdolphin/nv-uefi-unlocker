#!/usr/bin/env python3
"""Produce the five decrypted booter SEC plaintexts from the pinned
610.43.03 generated bindata. Keys derived in-memory from the documented
public family (keychain §7) and verified against the pinned KAT pairs;
key bytes are never printed or written anywhere."""
import re, sys, zlib, hashlib, os, struct, math, subprocess
from collections import Counter

GEN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "bindata")
OUT = os.path.dirname(os.path.abspath(__file__))

# --- AES-128-ECB via openssl (single-block ctr-free, nosalt, nopad) ---------
def aes_ecb_enc(key, block):
    p = subprocess.run(["openssl", "enc", "-aes-128-ecb", "-nosalt", "-K", key.hex(),
                        "-nopad"], input=block, capture_output=True)
    if p.returncode != 0:
        raise RuntimeError(p.stderr.decode())
    return p.stdout

def aes_ecb_dec(key, data):
    p = subprocess.run(["openssl", "enc", "-d", "-aes-128-ecb", "-nosalt",
                        "-K", key.hex(), "-nopad"], input=data, capture_output=True)
    if p.returncode != 0:
        raise RuntimeError(p.stderr.decode())
    return p.stdout

TAIL = bytes.fromhex("EFCDAB896745231032547698BADCFE")
KEYS = {fam: bytes([n]) + TAIL for fam, n in (("TU", 0x06), ("GA", 0x25))}
# KAT self-verify (pinned control values, docs/booter-secure-re-keychain.md)
assert aes_ecb_enc(KEYS["TU"], bytes(16)).hex() == "24e89313dcbd280aa71a071bed8f53c1"
assert aes_ecb_enc(KEYS["TU"], b"\xff"*16).hex() == "1610a8b51609725eb31e1e1fc13f22ab"
assert aes_ecb_enc(KEYS["GA"], bytes(16)).hex() == "717d1494eaca317ff106195258b38377"
assert aes_ecb_enc(KEYS["GA"], b"\xff"*16).hex() == "fd7e5b57768a309baabcc6903118c8f5"
print("[+] KAT PASS for both key slots (in-memory only)")

ARR_RE = re.compile(r"BINDATA_LABEL_(\w+)_data\[\]\s*=\s*\{(.*?)\}", re.S)
NUM_RE = re.compile(r"0x([0-9a-fA-F]+)ULL")

def load_arrays(path):
    txt = open(path, encoding="utf8", errors="replace").read()
    out = {}
    for label, body in ARR_RE.findall(txt):
        if "ULL" in body:
            # 615.x format: NvU64 word stream, LE packing
            vals = [int(m, 16) for m in NUM_RE.findall(body)]
            blob = b"".join(struct.pack("<Q", v) for v in vals)
        else:
            # 610.43.03 format: NvU8 byte array
            blob = bytes(int(m, 16) for m in re.findall(r"0x([0-9a-fA-F]{1,2})(?![0-9a-fA-F])", body))
        out[label] = blob
    return out, txt

def raw_inflate(blob, want):
    for trim in range(0, 16):
        try:
            d = zlib.decompressobj(-15)
            data = d.decompress(blob[:len(blob)-trim]) + d.flush()
            if len(data) == want:
                return data
        except Exception:
            continue
    raise RuntimeError(f"inflate failed: want={want} bloblen={len(blob)} blobhead={blob[:8].hex()}")

def entropy(pt):
    c = Counter(pt); n = len(pt)
    return -sum(v / n * math.log2(v / n) for v in c.values())

for fam in ["GA102", "AD102", "GA100", "TU102", "TU116"]:
    path = os.path.join(GEN, "NVIDIA-kernel-module-source-610.43.03", "src", "nvidia", "generated", f"g_bindata_kgspGetBinArchiveBooterLoadUcode_{fam}.c")
    arrs, txt = load_arrays(path)
    img = arrs.get("IMAGE_DBG"); hd = arrs.get("HEADER_DBG")
    if img is None or hd is None:
        print(f"[-] {fam}: missing IMAGE/HEADER DBG"); continue
    want = int(re.search(r"LABEL_IMAGE_DBG\b.*?DATA SIZE \(bytes\): (\d+)", txt, re.S).group(1))
    data = raw_inflate(img, want)
    open(os.path.join(OUT, f"{fam}_image_dbg.bin"), "wb").write(data)
    hwant = int(re.search(r"LABEL_HEADER_DBG\b.*?DATA SIZE \(bytes\): (\d+)", txt, re.S).group(1))
    f = struct.unpack("<%dI" % (hwant // 4), raw_inflate(hd, hwant))
    sec_off, sec_size = f[5], f[6]
    ct = data[sec_off:sec_off + sec_size]
    pad = (-len(ct)) % 16
    pt = aes_ecb_dec(KEYS["GA" if fam in ("GA102", "AD102", "GA100") else "TU"],
                     ct + b"\x00" * pad)[:sec_size]
    fn = os.path.join(OUT, f"{fam}_sec_plain.bin")
    open(fn, "wb").write(pt)
    first = pt[:12].hex()
    print(f"[+] {fam}: sec=[{sec_off:#x},{sec_off+sec_size:#x}) plain {len(pt)}B "
          f"entropy={entropy(pt):.3f} first={first} sha256={hashlib.sha256(pt).hexdigest()[:16]}..")
