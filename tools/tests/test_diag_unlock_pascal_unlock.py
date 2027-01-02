#!/usr/bin/env python3
"""PR #653 GP106 volatile-unlock core tests (offline; synthetic ROMs only).

Covers the BIP3 decoder/walk/fuse-gate, the host-replay VM (exec-flag
semantics, FUSECTRL whitelist enforcement at replay time), the unlock plan
gates and the image patcher - all against synthetic fixtures, never NVIDIA
firmware bytes. The zero-sense payload golden here is the same vector the
falcgen bip3.rs test asserts (tools/falcgen/src/bip3.rs
payload_bytes_shape_matches_pr653): keep the two in sync.
"""

import contextlib
import importlib.util
import io
import os
import struct
import sys
import unittest
from collections import defaultdict

TOOL_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                         "..", "diag-unlock.py")
_spec = importlib.util.spec_from_file_location("diag_unlock_pu", TOOL_PATH)
du = importlib.util.module_from_spec(_spec)
sys.modules["diag_unlock_pu"] = du
_spec.loader.exec_module(du)

GP102 = next(d for d in du.PASCAL_DIES if d["die_id"] == 0x132)
GP104 = next(d for d in du.PASCAL_DIES if d["die_id"] == 0x134)
GP106 = next(d for d in du.PASCAL_DIES if d["die_id"] == 0x136)
GP107 = next(d for d in du.PASCAL_DIES if d["die_id"] == 0x137)


class FakeBar:
    """BAR0 mock with a recording wr() (the unlock core writes)."""

    def __init__(self, regs=None):
        self.regs = defaultdict(int)
        if regs:
            self.regs.update(regs)
        self.writes = []

    def rd(self, off):
        return self.regs[off]

    def wr(self, off, val):
        self.regs[off] = val & 0xFFFFFFFF
        self.writes.append((off, val))


class _Clock:
    def __init__(self):
        self.us = 0


def zm(reg, val):
    return bytes([0x7A]) + struct.pack("<II", reg, val)


def call(target):
    return bytes([0x5B]) + struct.pack("<H", target)


def sleep(us):
    return bytes([0x74]) + struct.pack("<H", us)


def stock_state(en_sw=0, opt_tpc=1, defective=0, status=(1, 0),
                fs=(0x00040004, 0x00040005), shadows=None,
                opt_nvenc=0, nvenc_defective=0, status_nvenc=0):
    shadows = shadows or {a: 1 for a in du.PASCAL_UNLOCK_SHADOWS}
    shadows[0x0002_1324] = 4  # PR 卡 stock: OPT_PRIVKEY_ACC_DIS = 4
    return {"en_sw": en_sw, "opt_tpc_disable": opt_tpc,
            "opt_tpc_defective": defective, "status_opt_tpc": list(status),
            "gpc_fs": list(fs), "shadows": shadows,
            "opt_nvenc_disable": opt_nvenc,
            "opt_nvenc_defective": nvenc_defective,
            "status_opt_nvenc": status_nvenc}


class TestDecode(unittest.TestCase):
    def test_zm_reg_roundtrip(self):
        b = zm(0x0018_3A40, 0x1234_5678)
        step, nxt = du.bip3_decode_step(b, 0)
        self.assertEqual((step["name"], step["size"]), ("ZM_REG", 9))
        self.assertEqual(step["reg"], 0x0018_3A40)
        self.assertEqual(step["data"], 0x1234_5678)
        self.assertEqual(nxt, 9)

    def test_call_jump_done(self):
        step, _ = du.bip3_decode_step(call(0x85BA), 0)
        self.assertEqual((step["name"], step["target"], step["size"]),
                         ("SUB_DIRECT", 0x85BA, 3))
        step, _ = du.bip3_decode_step(bytes([0x5C, 0x30, 0x00]), 0)
        self.assertEqual((step["name"], step["target"]), ("JUMP", 0x30))
        step, _ = du.bip3_decode_step(bytes([0x71]), 0)
        self.assertEqual((step["name"], step["size"]), ("DONE", 1))

    def test_unknown_refuses(self):
        with self.assertRaises(du.PascalUnlockError):
            du.bip3_decode_step(bytes([0x00]), 0)
        with self.assertRaises(du.PascalUnlockError):
            du.bip3_decode_step(bytes([0xFF]), 0)

    def test_zm_reg_sequence_inline(self):
        b = bytes([0x58]) + struct.pack("<I", 0x137000) + bytes([2]) \
            + struct.pack("<II", 0xAA, 0xBB)
        step, nxt = du.bip3_decode_step(b, 0)
        self.assertEqual(step["name"], "ZM_REG_SEQUENCE")
        self.assertEqual(step["values"], [0xAA, 0xBB])
        self.assertEqual((step["size"], nxt), (6 + 8, 14))

    def test_sizes_match_nouveau(self):
        self.assertEqual(du.bip3_decode_step(bytes([0x4B]) + bytes(8), 0)[0]["size"], 9)
        self.assertEqual(du.bip3_decode_step(bytes([0x9A]) + bytes(6), 0)[0]["size"], 7)
        st, _ = du.bip3_decode_step(bytes([0xAA, 0, 0, 0]), 0)
        self.assertEqual((st["name"], st["size"], st["kind"]), ("RESERVED_AA", 4, "noop"))
        # 0x34 IO_RESTRICT_PLL: count at +7, 2-byte entries -> 12 + 2*n
        b34 = bytes([0x34]) + bytes(6) + bytes([2]) + bytes(8)
        st, _ = du.bip3_decode_step(b34, 0)
        self.assertEqual((st["name"], st["size"]), ("IO_RESTRICT_PLL", 16))
        # 0x49 INDEX_ADDRESS_LATCHED: count at +17, 2-byte entries -> 18 + 2*n
        b49 = bytes([0x49]) + bytes(16) + bytes([1]) + bytes(2)
        st, _ = du.bip3_decode_step(b49, 0)
        self.assertEqual((st["name"], st["size"]), ("INDEX_ADDRESS_LATCHED", 20))
        # truncated short ops raise PascalUnlockError, never IndexError
        for bad in (bytes([0x33]), bytes([0x75]), bytes([0xAA, 0, 0]),
                    bytes([0x7A, 0, 0])):
            with self.assertRaises(du.PascalUnlockError):
                du.bip3_decode_step(bad, 0)


class TestWalk(unittest.TestCase):
    def _synth(self):
        rom = bytearray(0x60)
        rom[0x10:0x13] = call(0x30)
        rom[0x13:0x16] = call(0x50)
        rom[0x16] = 0x71
        rom[0x17] = 0x71
        # 0x18..0x30 free padding
        o = 0x30
        rom[o:o + 9] = zm(0x0010_0C00, 0xDEAD_BEEF)
        rom[o + 9:o + 12] = sleep(100)
        rom[o + 12:o + 21] = zm(0x0011_8340, 5)
        rom[o + 21] = 0x71
        rom[0x50] = 0x71
        return bytes(rom)

    def test_walk_follows_calls(self):
        rep = du.bip3_walk(self._synth(), 0x10)
        self.assertIn(0x30, rep["targets"])
        self.assertIn(0x50, rep["targets"])
        self.assertEqual(rep["histogram"]["ZM_REG"], 2)
        self.assertEqual(rep["histogram"]["TIME"], 1)
        addrs = [w[1] for w in rep["writes"]]
        self.assertIn(0x0010_0C00, addrs)
        self.assertIn(0x0011_8340, addrs)

    def test_free_padding_not_covered(self):
        rep = du.bip3_walk(self._synth(), 0x10)
        self.assertFalse(du.bip3_covered(rep["spans"], 0x20))
        self.assertNotIn(0x20, rep["targets"])

    def test_walk_expands_multi_write_and_indirect(self):
        body = (bytes([0x58]) + struct.pack("<I", 0x0011_8340) + bytes([2])
                + struct.pack("<II", 0x1111_1111, 0x2222_2222)
                + bytes([0x91]) + struct.pack("<I", 0x0011_8350) + bytes([2])
                + struct.pack("<II", 0xAAAA_AAAA, 0xBBBB_BBBB)
                + bytes([0x5A]) + struct.pack("<IH", 0x0011_8360, 0x80)
                + bytes([0x71]))
        rom = bytearray(0x10) + body
        rom.extend(bytes(0x80 - len(rom)))
        rom.extend(struct.pack("<I", 0xDEAD_BEEF))
        w = du.bip3_walk(bytes(rom), 0x10)
        pairs = [(a, v) for _, a, v, _ in w["writes"]]
        self.assertIn((0x0011_8340, 0x1111_1111), pairs)
        self.assertIn((0x0011_8344, 0x2222_2222), pairs)
        self.assertIn((0x0011_8350, 0xAAAA_AAAA), pairs)
        self.assertIn((0x0011_8350, 0xBBBB_BBBB), pairs)
        self.assertNotIn(0x0011_8354, [a for a, _ in pairs])
        self.assertIn((0x0011_8360, 0xDEAD_BEEF), pairs)

    def test_walk_rejects_indirect_sub_and_overlap(self):
        rom = bytearray(0x10) + bytes([0x6B, 0x00, 0x71])
        with self.assertRaises(du.PascalUnlockError):
            du.bip3_walk(bytes(rom), 0x10)
        rom = bytearray(0x10)
        rom.extend(call(0))
        rom.append(0x71)
        start = len(rom)
        rom.extend(zm(0x0011_8340, 1))
        rom.append(0x71)
        rom[0x11:0x13] = struct.pack("<H", start + 4)
        with self.assertRaises(du.PascalUnlockError):
            du.bip3_walk(bytes(rom), 0x10)


class TestFuseGate(unittest.TestCase):
    def _w(self, addr, val):
        return [("ZM_REG", addr, val, False)]

    def test_whitelist_clean_regression(self):
        # 回归：FUSECTRL 白名单值不得落入 allowlist 分支（双实现同 bug）
        writes = [("ZM_REG", du.PASCAL_UNLOCK_FUSECTRL, v, False)
                  for v in du.PASCAL_UNLOCK_FUSECTRL_VALUES]
        writes += [("ZM_REG", du.PASCAL_UNLOCK_EN_SW, 1, False),
                   ("ZM_REG", du.PASCAL_UNLOCK_OPT_TPC_DISABLE, 0, False),
                   ("ZM_REG", du.PASCAL_UNLOCK_OPT_NVENC_DISABLE, 0, False)]
        writes += [("ZM_REG", a, 1, False) for a in du.PASCAL_UNLOCK_SHADOWS]
        self.assertEqual(du.pascal_unlock_fuse_gate(writes), [])

    def test_burn_refused(self):
        v = du.pascal_unlock_fuse_gate(self._w(0x21000, 0x0400_0002))
        self.assertTrue(v and "CMD_WRITE" in v[0] or v)

    def test_fusewdata_refused(self):
        self.assertTrue(du.pascal_unlock_fuse_gate(self._w(0x2100C, 1)))

    def test_stranger_fuse_write_refused(self):
        self.assertTrue(du.pascal_unlock_fuse_gate(self._w(0x21500, 1)))

    def test_stock_fuse_baseline_allows_only_unchanged_stock_writes(self):
        stock = [("ZM_REG_SEQUENCE", 0x219fc, 0x11111111, False),
                 ("NV_REG", 0x21800, None, True)]
        baseline = du.pascal_unlock_fuse_baseline(stock)
        self.assertEqual(
            du.pascal_unlock_fuse_gate(stock, baseline), [])
        # A patched image may keep the exact stock write ...
        self.assertEqual(
            du.pascal_unlock_fuse_gate(
                [("ZM_REG_SEQUENCE", 0x219fc, 0x11111111, False)], baseline),
            [])
        # ... but a changed value or a new NV_FUSE address is refused.
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG_SEQUENCE", 0x219fc, 0x22222222, False)], baseline))
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG_SEQUENCE", 0x219f8, 0x11111111, False)], baseline))
        # Hard gates still win over the baseline.
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG", 0x2100C, 1, False)], baseline))

    def test_pascal_pmu_extended_opcodes_decode_and_gate(self):
        # 0x9e: one-byte no-write opcode
        w = du.bip3_walk(bytes(0x10) + bytes([0x9e, 0x71]), 0x10)
        self.assertEqual([s["name"] for s in w["steps"].values()], ["OP_9E", "DONE"])
        # 0xac: 13-byte inline register condition (read-only)
        cond = bytes([0xac]) + struct.pack("<III", 0x21c1c, 0x3f, 0x20)
        w = du.bip3_walk(bytes(0x10) + cond + bytes([0x71]), 0x10)
        self.assertEqual(w["steps"][0x10]["name"], "COND_NV_REG")
        self.assertEqual(w["steps"][0x10]["size"], 13)
        self.assertEqual(w["writes"], [])
        # 0xaf: rows x nregs table write
        rows, nregs = 2, 3
        body = (bytes([0xaf, rows, nregs])
                + struct.pack("<III", 0x984918, 0x98491c, 0x984920)
                + struct.pack("<IIIIII", 1, 2, 3, 4, 5, 6)
                + bytes([0x71]))
        w = du.bip3_walk(bytes(0x10) + body, 0x10)
        self.assertEqual(w["steps"][0x10]["name"], "ZM_REG_TABLE")
        self.assertEqual(w["steps"][0x10]["size"], 3 + nregs * 4 + rows * nregs * 4)
        self.assertEqual(w["writes"], [
            ("ZM_REG_TABLE", 0x984918, 1, False),
            ("ZM_REG_TABLE", 0x98491c, 2, False),
            ("ZM_REG_TABLE", 0x984920, 3, False),
            ("ZM_REG_TABLE", 0x984918, 4, False),
            ("ZM_REG_TABLE", 0x98491c, 5, False),
            ("ZM_REG_TABLE", 0x984920, 6, False),
        ])
        # A table write that targets FUSECTRL with CMD_WRITE is refused.
        bad = (bytes([0xaf, 1, 2])
               + struct.pack("<II", du.PASCAL_UNLOCK_FUSECTRL, 0x200)
               + struct.pack("<II", 0x04000002, 0x04000000)
               + bytes([0x71]))
        wb = du.bip3_walk(bytes(0x10) + bad, 0x10)
        self.assertTrue(du.pascal_unlock_fuse_gate(wb["writes"]))

    def test_rmw_and_unknown_fusectrl_refused(self):
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("NV_REG", du.PASCAL_UNLOCK_FUSECTRL, 0x0400_0000, True)]))
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("COPY_NV_REG", du.PASCAL_UNLOCK_FUSECTRL, None, True)]))
        # 0x58 expanding into FUSECTRL with CMD_WRITE (second address)
        body = (bytes([0x58]) + struct.pack("<I", du.PASCAL_UNLOCK_FUSECTRL - 4)
                + bytes([2]) + struct.pack("<II", 0, 0x0400_0002) + bytes([0x71]))
        rom = bytes(0x10) + body
        w = du.bip3_walk(rom, 0x10)
        self.assertTrue(du.pascal_unlock_fuse_gate(w["writes"]))

    def test_flag_mangled_and_lowbit_addresses_refused(self):
        # nouveau init_nvreg clears low 2 bits and applies head/OR/link flags:
        # both must not bypass the fuse gate.
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG", 0x8002_1000, 0x0400_0002, False)]))
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG", du.PASCAL_UNLOCK_FUSECTRL | 1, 0x0400_0002, False)]))
        self.assertTrue(du.pascal_unlock_fuse_gate(
            [("ZM_REG", 0x0002_100D, 1, False)]))  # FUSEWDATA|1 -> 0x2100C
        self.assertEqual(du.pascal_unlock_fuse_gate(
            [("ZM_REG", 0x6800_0000, 0x1, False)]), [])

    def test_table_opcodes_writes_are_expanded(self):
        rom = bytearray(synth_vbios())
        # BIT 'I' data at 0x85B9 + 0x04 = macro table pointer
        rom[0x85B9 + 4:0x85B9 + 6] = struct.pack("<H", 0x8800)
        rom[0x8800:0x8808] = (struct.pack("<I", 0x0002_100C)
                              + struct.pack("<I", 1))
        # script: MACRO 0 ; DONE
        rom[0x85E1:0x85E4] = bytes([0x6F, 0x00, 0x71])
        w = du.bip3_walk(bytes(rom), 0x85E1, 4)
        self.assertIn(("MACRO", 0x0002_100C, 1, False), w["writes"])
        self.assertTrue(du.pascal_unlock_fuse_gate(w["writes"]))

        # XLAT writing FUSECTRL (RMW) is refused even with a benign literal.
        rom2 = bytearray(synth_vbios())
        xlat = (bytes([0x96]) + struct.pack("<I", 0) + bytes([0, 0, 0])
                + struct.pack("<I", du.PASCAL_UNLOCK_FUSECTRL)
                + struct.pack("<I", 0xFFFF_FFFF) + bytes([0, 0x71]))
        rom2[0x85E1:0x85E1 + len(xlat)] = xlat
        w2 = du.bip3_walk(bytes(rom2), 0x85E1, 4)
        self.assertIn(("XLAT", du.PASCAL_UNLOCK_FUSECTRL, None, True),
                      w2["writes"])
        self.assertTrue(du.pascal_unlock_fuse_gate(w2["writes"]))

        # IO_RESTRICT_PROG (0x32): every table value can hit the target reg.
        rom3 = bytearray(synth_vbios())
        iop = (bytes([0x32]) + struct.pack("<H", 0) + bytes([0, 0, 0, 2])
               + struct.pack("<I", du.PASCAL_UNLOCK_FUSECTRL)
               + struct.pack("<II", 0x0400_0002, 0x0400_0003)
               + bytes([0x71]))
        rom3[0x85E1:0x85E1 + len(iop)] = iop
        w3 = du.bip3_walk(bytes(rom3), 0x85E1, 4)
        self.assertTrue(du.pascal_unlock_fuse_gate(w3["writes"]))


class TestVm(unittest.TestCase):
    ENTRY = 0x10  # offset 0 是帧终止哨兵（nouveau 语义），脚本不放在 0

    def _vm(self, rom, regs=None):
        bar = FakeBar(regs)
        clk = _Clock()
        vm = du.Bip3Vm(rom, rd32=lambda r: bar.rd(r),
                       wr32=lambda r, v: bar.wr(r, v),
                       delay_us=lambda us: setattr(clk, "us", clk.us + us),
                       condition_table=None)
        return vm, bar, clk

    @staticmethod
    def _at(body):
        rom = bytearray(0x10)
        rom.extend(body)
        return bytes(rom)

    def test_entry_zero_refused(self):
        vm, _, _ = self._vm(bytes([0x71]))
        with self.assertRaises(du.PascalUnlockError):
            vm.run(0)

    def test_zm_reg_writes_and_delay(self):
        rom = self._at(zm(0x0011_8340, 0x77) + sleep(5000) + bytes([0x71]))
        vm, bar, clk = self._vm(rom)
        rep = vm.run(self.ENTRY)
        self.assertEqual(bar.regs[0x0011_8340], 0x77)
        self.assertEqual(clk.us, 5000)
        self.assertEqual(rep["steps"], 3)

    def test_pmc_enable_forces_bit0(self):
        rom = self._at(zm(0x200, 0x20) + bytes([0x71]))
        vm, bar, _ = self._vm(rom)
        vm.run(self.ENTRY)
        self.assertEqual(bar.regs[0x200], 0x21)  # nouveau 特例

    def test_done_returns_from_call(self):
        # stub: CALL sub; DONE  | sub: zm; DONE
        rom = bytearray(0x40)
        rom[0x10:0x13] = call(0x30)
        rom[0x13] = 0x71
        rom[0x30:0x39] = zm(0x0011_8340, 9)
        rom[0x39] = 0x71
        vm, bar, _ = self._vm(bytes(rom))
        vm.run(self.ENTRY)
        self.assertEqual(bar.regs[0x0011_8340], 9)

    def test_strap_condition_gates_resume(self):
        # 条件不满足 → 写被抑制；RESUME (0x72) 重启执行位
        rom = self._at(bytes([0x73]) + struct.pack("<II", 0xF, 0x5)
                       + zm(0x0011_8340, 1)
                       + bytes([0x72])
                       + zm(0x0011_8350, 2)
                       + bytes([0x71]))
        vm, bar, _ = self._vm(rom, regs={0x0010_1000: 0x1})
        vm.run(self.ENTRY)
        self.assertNotIn(0x0011_8340, [w[0] for w in bar.writes])
        self.assertEqual(bar.regs[0x0011_8350], 2)

    def test_fusectrl_burn_aborts_before_write(self):
        rom = self._at(zm(0x21000, 0x0400_0002) + bytes([0x71]))
        vm, bar, _ = self._vm(rom)
        with self.assertRaises(du.PascalUnlockError):
            vm.run(self.ENTRY)
        self.assertEqual(bar.writes, [])  # 零写发生

    def test_fusewdata_aborts_before_write(self):
        rom = self._at(zm(0x2100C, 1) + bytes([0x71]))
        vm, bar, _ = self._vm(rom)
        with self.assertRaises(du.PascalUnlockError):
            vm.run(self.ENTRY)
        self.assertEqual(bar.writes, [])

    def test_table_opcode_refused_at_replay(self):
        rom = self._at(bytes([0x69, 0xD4, 0x03, 0x00, 0x00])
                       + bytes([0x71]))  # IO (VGA) = decode-only 类
        vm, bar, _ = self._vm(rom)
        with self.assertRaises(du.PascalUnlockError):
            vm.run(self.ENTRY)
        self.assertEqual(bar.writes, [])

    def test_repeat(self):
        rom = self._at(bytes([0x33, 2]) + zm(0x0011_8340, 1)
                       + bytes([0x36, 0x71]))
        vm, bar, _ = self._vm(rom)
        vm.run(self.ENTRY)
        self.assertEqual(len([w for w in bar.writes
                              if w[0] == 0x0011_8340]), 2)  # 重复两轮

    def test_call_and_jump_gated_by_condition(self):
        body = (bytes([0x73]) + struct.pack("<II", 0xF, 5)
                + call(0x30)
                + bytes([0x5C]) + struct.pack("<H", 0x40)
                + zm(0x0011_8340, 0xAA) + bytes([0x71]))
        rom = bytearray(self._at(body))
        rom.extend(bytes(0x30 - len(rom)))
        rom.extend(zm(0x0011_8350, 0xBB) + bytes([0x71]))
        rom.extend(bytes(0x40 - len(rom)))
        rom.extend(zm(0x0011_8360, 0xCC) + bytes([0x71]))
        vm, bar, _ = self._vm(bytes(rom), regs={0x0010_1000: 0})
        vm.run(self.ENTRY)
        waddrs = [w[0] for w in bar.writes]
        self.assertNotIn(0x0011_8340, waddrs)
        self.assertNotIn(0x0011_8350, waddrs)
        self.assertNotIn(0x0011_8360, waddrs)

    def test_zm_reg_group_same_addr_and_reset_forced(self):
        body = (bytes([0x91]) + struct.pack("<I", 0x0011_8340) + bytes([2])
                + struct.pack("<II", 0x1111_1111, 0x2222_2222)
                + bytes([0x73]) + struct.pack("<II", 0xF, 5)
                + bytes([0x65]) + struct.pack("<III", 0x0011_8350, 0xA, 0xB)
                + bytes([0x71]))
        vm, bar, _ = self._vm(self._at(body), regs={0x0011_8350: 0x99})
        vm.run(self.ENTRY)
        self.assertEqual(bar.regs[0x0011_8340], 0x2222_2222)
        self.assertEqual(bar.regs[0x0011_8350], 0xB)

    def test_copy_nv_reg_dmask_and_shift(self):
        body = (bytes([0x5F]) + struct.pack("<IBIII", 0x100, 1, 0xFFFF_FFFF, 0, 0x0011_8340)
                + struct.pack("<I", 0xF0) + bytes([0x71]))
        vm, bar, _ = self._vm(self._at(body), regs={0x100: 0x10, 0x0011_8340: 0xA5})
        vm.run(self.ENTRY)
        self.assertEqual(bar.regs[0x0011_8340], 0xA8)

    def test_depth_limit_and_top_level_end_repeat(self):
        rom = bytearray(0x10) + call(0x10) + bytes([0x71])
        vm, _, _ = self._vm(bytes(rom))
        with self.assertRaises(du.PascalUnlockError):
            vm.run(self.ENTRY)
        rom2 = self._at(bytes([0x36]) + zm(0x0011_8340, 5) + bytes([0x71]))
        vm2, bar2, _ = self._vm(rom2)
        vm2.run(self.ENTRY)
        self.assertEqual(bar2.regs[0x0011_8340], 5)


class TestPlanAndPayload(unittest.TestCase):
    def test_plan_gates(self):
        with self.assertRaises(du.PascalUnlockError):  # 非 cold
            du.pascal_unlock_plan(GP106, stock_state(en_sw=1))
        with self.assertRaises(du.PascalUnlockError):  # 无可解
            du.pascal_unlock_plan(GP106, stock_state(opt_tpc=0))
        with self.assertRaises(du.PascalUnlockError):  # 缺陷重叠
            du.pascal_unlock_plan(GP106, stock_state(defective=1))
        plan = du.pascal_unlock_plan(GP106, stock_state())
        self.assertEqual(plan["released_tpcs"], 1)
        self.assertEqual(plan["expected_status"][0], 0)
        self.assertEqual(plan["expected_gpc_fs"][0], 0x00040005)

    def test_payload_golden_shared_with_falcgen(self):
        # 与 tools/falcgen/src/bip3.rs payload_bytes_shape_matches_pr653
        # 同一影子向量：13 写 ×9 + 2 延时 ×3 = 123 B
        st = stock_state()
        p = du.pascal_unlock_payload_bytes(st)
        self.assertEqual(len(p), 123)
        self.assertEqual(p[:9], zm(du.PASCAL_UNLOCK_FUSECTRL, 0x0400_0000))
        self.assertEqual(p[18:21], bytes([0x74, 0x88, 0x13]))  # 5 ms
        self.assertEqual(p[-9:], zm(du.PASCAL_UNLOCK_SHADOWS[-1], 1))
        # 全部写值过熔丝门（跨实现一致性）
        writes = []
        i = 0
        while i < len(p):
            step, nxt = du.bip3_decode_step(p, i)
            if step["kind"] in ("write", "rmw"):
                writes.append((step["name"], step["reg"], step.get("data"),
                               step["kind"] == "rmw"))
            i = nxt
        self.assertEqual(len(writes), 13)
        self.assertEqual(du.pascal_unlock_fuse_gate(writes), [])

    def test_nvenc_release_and_compact_payload(self):
        # PR #674 GP104 P4000: stock OPT_NVENC_DISABLE=2 -> 0 clears the
        # NVENC1 cut. The 118-byte payload uses 0x58 for the four consecutive
        # 0x2163c..0x21648 shadows and fits the two GP104 0x71 padding slots.
        st = stock_state(opt_tpc=0x3f, status=(0x1f, 1, 0, 0),
                         fs=(0x00040000, 0x00040004, 0x00040004, 0x00040004),
                         opt_nvenc=2, status_nvenc=2)
        plan = du.pascal_unlock_plan(GP104, st)
        self.assertEqual(plan["nvenc_release"], 2)
        self.assertEqual(plan["expected_opt_nvenc_disable"], 0)
        self.assertEqual(plan["expected_status_nvenc"], 0)
        p = du.pascal_unlock_payload_bytes(st)
        self.assertEqual(len(p), 118)
        self.assertEqual(p[-22], 0x58)
        w = du.bip3_walk(bytes(0x10) + p + bytes([0x71]), 0x10)
        writes = w["writes"]
        self.assertEqual(len(writes), 14)  # 0x58 expands to four shadow writes
        self.assertTrue(any(a == du.PASCAL_UNLOCK_OPT_NVENC_DISABLE and v == 0
                            for _n, a, v, _r in writes))
        self.assertEqual(du.pascal_unlock_fuse_gate(writes), [])
        # defect-marked NVENC1 must stay disabled and the payload falls back
        # to the exact PR #653 123-byte shape
        st_def = stock_state(opt_tpc=0x3f, status=(0x1f, 1, 0, 0),
                             fs=(0x00040004,) * 4,
                             opt_nvenc=2, nvenc_defective=2,
                             status_nvenc=2)
        plan_def = du.pascal_unlock_plan(GP104, st_def)
        self.assertEqual(plan_def["nvenc_release"], 0)
        self.assertEqual(plan_def["expected_opt_nvenc_disable"], 2)
        self.assertEqual(plan_def["expected_status_nvenc"], 2)
        self.assertEqual(len(du.pascal_unlock_payload_bytes(st_def)), 123)
        # unreadable NVENC snapshot skips the write but does not block TPC
        st_none = stock_state(opt_tpc=0x3f, status=(0x1f, 1, 0, 0),
                              fs=(0x00040004,) * 4,
                              opt_nvenc=None, status_nvenc=None)
        plan_none = du.pascal_unlock_plan(GP104, st_none)
        self.assertEqual(plan_none["nvenc_release"], 0)
        self.assertIsNone(plan_none["expected_opt_nvenc_disable"])
        self.assertEqual(len(du.pascal_unlock_payload_bytes(st_none)), 123)
        # end-to-end patcher re-decodes 0x58 and passes the fuse gate
        rom, prep = du.pascal_patch_image(bytes(synth_vbios()), st)
        self.assertEqual(prep["payload_len"], 118)
        self.assertIn(du.PASCAL_UNLOCK_OPT_NVENC_DISABLE,
                      [w[1] for w in prep["fuse_writes"]])

    def test_gp102_geometry_and_evidence_allowlist(self):
        # PR #665 GTX 1080 Ti 1b06: 6 GPC x 5 TPC, OPT_TPC_DISABLE=0x21
        # releases TPC0 in GPC0 and GPC1 (28 -> 30 SM).
        self.assertEqual(du.PASCAL_UNLOCK_EVIDENCE_IDS, {
            0x1C02: 0x136, 0x1B06: 0x132, 0x1B81: 0x134})
        st = stock_state(opt_tpc=0x21, status=(1, 1, 0, 0, 0, 0),
                         fs=(0x00040004,) * 6)
        plan = du.pascal_unlock_plan(GP102, st)
        self.assertEqual(plan["released_tpcs"], 2)
        self.assertEqual(plan["expected_status"], [0] * 6)
        self.assertEqual(plan["expected_gpc_fs"][:2], [0x00040005] * 2)
        self.assertEqual(plan["expected_gpc_fs"][2:], [0x00040004] * 4)
        # bits outside the 30-bit geometry are refused (bit 30)
        with self.assertRaises(du.PascalUnlockError):
            du.pascal_unlock_plan(GP102, stock_state(opt_tpc=0x4000_0001,
                                                     status=(1,) * 6,
                                                     fs=(0x00040004,) * 6))
        # GP104 4 GPC x 5 TPC: 0x8001 releases TPC0 of GPC0 + TPC0 of GPC3;
        # bit 20 is outside the 20-bit geometry
        plan104 = du.pascal_unlock_plan(
            GP104, stock_state(opt_tpc=0x8001, status=(1, 0, 0, 1),
                               fs=(0x00040004,) * 4))
        self.assertEqual(plan104["released_tpcs"], 2)
        self.assertEqual(plan104["expected_gpc_fs"],
                         [0x00040005, 0x00040004, 0x00040004, 0x00040005])
        with self.assertRaises(du.PascalUnlockError):
            du.pascal_unlock_plan(GP104, stock_state(opt_tpc=0x10_0001,
                                                     status=(1,) * 4,
                                                     fs=(0x00040004,) * 4))

    def test_unreadable_defective_or_status_refused(self):
        st = stock_state()
        st["opt_tpc_defective"] = None
        with self.assertRaises(du.PascalUnlockError):
            du.pascal_unlock_plan(GP106, st)
        st = stock_state()
        st["status_opt_tpc"][0] = None
        with self.assertRaises(du.PascalUnlockError):
            du.pascal_unlock_plan(GP106, st)

    def test_register_constants_and_oracle_digest_validation(self):
        self.assertEqual(du.PASCAL_UNLOCK_PTOP_SCRATCH1, 0x0002_240C)
        self.assertEqual(du.PASCAL_UNLOCK_OPT_TPC_DEFECTIVE, 0x0002_15C8)
        stock = bytes(range(48))
        h0, h1 = bytes([0x22]) * 16, bytes([0x33]) * 16
        du._pascal_validate_oracle_digests(h0, h1, stock)
        for bad in ((bytes(16), h1), (h0, bytes([0xFF]) * 16),
                    (stock[0:16], h1), (h0, h0)):
            with self.assertRaises(du.PascalUnlockError):
                du._pascal_validate_oracle_digests(bad[0], bad[1], stock)


class TestReadback(unittest.TestCase):
    def test_readback_uses_scratch1_at_0x2240c(self):
        st = stock_state()
        plan = du.pascal_unlock_plan(GP106, st)
        base = {
            du.PASCAL_UNLOCK_EN_SW: 1,
            du.PASCAL_UNLOCK_OPT_TPC_DISABLE: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC + 4: 0,
            du.PASCAL_UNLOCK_GPC_BASE + 0x2608: 0x00040005,
            du.PASCAL_UNLOCK_GPC_BASE + 0x8000 + 0x2608: 0x00040005,
            du.PASCAL_UNLOCK_FUSECTRL: 0xC004_0000,
            du.PASCAL_UNLOCK_PTOP_SCRATCH1: 2,
            du.PASCAL_UNLOCK_PMC_ENABLE: 0x1000,
        }
        base.update({a: v for a, v in st["shadows"].items()})
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            self.assertTrue(du._pascal_readback_verify(FakeBar(base), GP106, plan, st))
        # PGRAPH gated off: GPC_FS reads 0xbadf poison, must defer not fail
        deferred = dict(base)
        deferred[du.PASCAL_UNLOCK_PMC_ENABLE] = 0
        for g in range(len(GP106["widths"])):
            deferred.pop(du.PASCAL_UNLOCK_GPC_BASE + g * 0x8000 + 0x2608, None)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(du._pascal_readback_verify(FakeBar(deferred), GP106, plan, st))
        bad = dict(base)
        del bad[du.PASCAL_UNLOCK_PTOP_SCRATCH1]  # reads 0 -> bit1 missing
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(du._pascal_readback_verify(FakeBar(bad), GP106, plan, st))
        bad2 = dict(base)
        bad2[du.PASCAL_UNLOCK_FUSECTRL] = 0xBADF_5040  # poison low bits 0
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(du._pascal_readback_verify(FakeBar(bad2), GP106, plan, st))


class TestNvencReadback(unittest.TestCase):
    def test_nvenc_readback_mismatch(self):
        st = stock_state(opt_tpc=0x3f, status=(0x1f, 1, 0, 0),
                         fs=(0x00040000, 0x00040004, 0x00040004, 0x00040004),
                         opt_nvenc=2, status_nvenc=2)
        plan = du.pascal_unlock_plan(GP104, st)
        base = {
            du.PASCAL_UNLOCK_EN_SW: 1,
            du.PASCAL_UNLOCK_OPT_TPC_DISABLE: 0,
            du.PASCAL_UNLOCK_OPT_NVENC_DISABLE: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_NVENC: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC + 4: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC + 8: 0,
            du.PASCAL_UNLOCK_STATUS_OPT_TPC + 12: 0,
            du.PASCAL_UNLOCK_GPC_BASE + 0x2608: 0x00040005,
            du.PASCAL_UNLOCK_GPC_BASE + 0x8000 + 0x2608: 0x00040005,
            du.PASCAL_UNLOCK_GPC_BASE + 0x10000 + 0x2608: 0x00040004,
            du.PASCAL_UNLOCK_GPC_BASE + 0x18000 + 0x2608: 0x00040004,
            du.PASCAL_UNLOCK_FUSECTRL: 0xC004_0000,
            du.PASCAL_UNLOCK_PTOP_SCRATCH1: 2,
            du.PASCAL_UNLOCK_PMC_ENABLE: 0x1000,
        }
        base.update({a: v for a, v in st["shadows"].items()})
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(du._pascal_readback_verify(FakeBar(base), GP104, plan, st))
        bad = dict(base)
        bad[du.PASCAL_UNLOCK_OPT_NVENC_DISABLE] = 2
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(du._pascal_readback_verify(FakeBar(bad), GP104, plan, st))
        bad2 = dict(base)
        bad2[du.PASCAL_UNLOCK_STATUS_OPT_NVENC] = 2
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertFalse(du._pascal_readback_verify(FakeBar(bad2), GP104, plan, st))


def synth_vbios():
    """Synthetic 256 KiB VBIOS: legacy image + BIT 'I' + stub/script/free
    padding shaped like the GP104/GP106 containers (no NVIDIA bytes)."""
    rom = bytearray(0x40000)
    rom[0:2] = b"\x55\xaa"
    rom[0x18:0x1A] = struct.pack("<H", 0x1C)  # PCIR at 0x1C
    rom[0x1C:0x20] = b"PCIR"
    rom[0x1C + 0x0A:0x1C + 0x0C] = struct.pack("<H", 28)  # PCIR hdr len
    rom[0x1C + 0x10:0x1C + 0x12] = struct.pack("<H", 0x200)  # len/512 = 256 KiB
    rom[0x1C + 0x14] = 0x00  # code type x86
    # BIT header at 0x210, one token ('I')
    bit = 0x210
    rom[bit:bit + 6] = b"\xff\xb8BIT\x00"
    rom[bit + 8] = 12
    rom[bit + 9] = 6
    rom[bit + 10] = 1
    e = bit + 12
    rom[e] = ord("I")
    rom[e + 2:e + 4] = struct.pack("<H", 0x28)
    rom[e + 4:e + 6] = struct.pack("<H", 0x85B9)
    rom[0x85B9:0x85BB] = struct.pack("<H", 0x8600)  # script table
    rom[0x8600:0x8602] = struct.pack("<H", 0x85E1)
    rom[0x8602:0x8604] = struct.pack("<H", 0)
    # entry stub: CALL 0x8700(main sub); CALL 0x8604(noop); DONE DONE
    rom[0x85E1:0x85E4] = call(0x8700)
    rom[0x85E4:0x85E7] = call(0x8604)
    rom[0x85E7] = 0x71
    rom[0x85E8] = 0x71
    rom[0x8604] = 0x71  # noop target
    # main sub at 0x8700: a write + DONE
    rom[0x8700:0x8709] = zm(0x0011_8340, 5)
    rom[0x8709] = 0x71
    # free 0x71 padding 0x8710..0x8800 (patch area)
    for i in range(0x8710, 0x8800):
        rom[i] = 0x71
    # BIT header checksum
    rom[bit + 11] = (-(sum(rom[bit:bit + 11]) & 0xFF)) & 0xFF
    # legacy image checksum (last byte of the 256 KiB image)
    s = sum(rom[0:0x3FFFF]) & 0xFF
    rom[0x3FFFF] = (-s) & 0xFF
    return rom


def synth_pmu_rom():
    """Compact synthetic ROM with a valid image chain (incl. type 0xE0
    expansion adjust), BIT 'I' tables/scripts blob offsets and BIT 'p'
    ucode descriptors for PRE_OS (0x01) + DEVINIT (0x04). No NVIDIA bytes."""
    rom = bytearray(0x2000)

    def image(base, sig, tag, blocks, code_type):
        rom[base:base + 2] = sig
        rom[base + 0x18:base + 0x1A] = struct.pack("<H", 0x1C)
        p = base + 0x1C
        rom[p:p + 4] = tag
        rom[p + 0x0A:p + 0x0C] = struct.pack("<H", 28)
        rom[p + 0x10:p + 0x12] = struct.pack("<H", blocks)
        rom[p + 0x14] = code_type

    image(0x000, b"\x55\xaa", b"PCIR", 4, 0x00)   # image0: 0x800 (image0_size)
    image(0x800, b"\x55\xaa", b"PCIR", 2, 0x03)   # image1: 0x400
    image(0xC00, b"VN", b"NPDS", 4, 0xE0)         # first 0xE0 -> delta +0x400

    # BIT header at 0x100: tokens 'I' (off 0x180), 'p' (off 0x1A0), 'M' (off 0x1C0)
    bit = 0x100
    rom[bit:bit + 6] = b"\xff\xb8BIT\x00"
    rom[bit + 8] = 12
    rom[bit + 9] = 6
    rom[bit + 10] = 3
    e = bit + 12
    rom[e] = ord("I")
    rom[e + 1] = 1
    rom[e + 2:e + 4] = struct.pack("<H", 0x1C)
    rom[e + 4:e + 6] = struct.pack("<H", 0x180)
    e += 6
    rom[e] = ord("p")
    rom[e + 1] = 2
    rom[e + 2:e + 4] = struct.pack("<H", 4)
    rom[e + 4:e + 6] = struct.pack("<H", 0x1A0)
    e += 6
    rom[e] = ord("M")
    rom[e + 1] = 2
    rom[e + 2:e + 4] = struct.pack("<H", 3)
    rom[e + 4:e + 6] = struct.pack("<H", 0x1C0)
    rom[0x1C0] = 4
    rom[bit + 11] = (-(sum(rom[bit:bit + 11]) & 0xFF)) & 0xFF

    # BIT 'I' data at 0x180: tables @0x400 len 0x20; scripts @0x480 len 0x100
    for i in range(0x400, 0x420):
        rom[i] = (i - 0x400) & 0xFF
    for i in range(0x480, 0x580):
        rom[i] = 0x71
    rom[0x180 + 0x14:0x180 + 0x16] = struct.pack("<H", 0x400)
    rom[0x180 + 0x16:0x180 + 0x18] = struct.pack("<H", 0x20)
    rom[0x180 + 0x18:0x180 + 0x1A] = struct.pack("<H", 0x480)
    rom[0x180 + 0x1A:0x180 + 0x1C] = struct.pack("<H", 0x100)

    # BIT 'p' ucode table: logical pointer >= image0_size -> physical +0x400
    rom[0x1A0:0x1A4] = struct.pack("<I", 0x900)   # ucode table at phys 0xD00
    tbl = 0xD00
    rom[tbl:tbl + 4] = bytes([1, 6, 6, 3])
    entries = [(0x01, 0x700), (0x04, 0xA00), (0x05, 0xB00)]
    for i, (app, desc) in enumerate(entries):
        ee = tbl + 6 + i * 6
        rom[ee] = app
        rom[ee + 2:ee + 6] = struct.pack("<I", desc)

    def desc(phys, init, args, boot_pmu, boot_size, code_size, data_off,
             data_pmu, data_size):
        rom[phys + 0x08:phys + 0x0C] = struct.pack("<I", init)
        rom[phys + 0x0C:phys + 0x10] = struct.pack("<I", args)
        rom[phys + 0x10:phys + 0x14] = struct.pack("<I", boot_pmu)
        rom[phys + 0x18:phys + 0x1C] = struct.pack("<I", 0)
        rom[phys + 0x1C:phys + 0x20] = struct.pack("<I", boot_size)
        rom[phys + 0x20:phys + 0x24] = struct.pack("<I", code_size)
        rom[phys + 0x24:phys + 0x28] = struct.pack("<I", data_off)
        rom[phys + 0x28:phys + 0x2C] = struct.pack("<I", data_pmu)
        rom[phys + 0x2C:phys + 0x30] = struct.pack("<I", data_size)

    # app 0x04 logical desc 0xA00 -> phys 0xE00; boot/code/data after +0x30
    desc(0xE00, 0x1111, 0x2222, 0x100, 0x10, 0x10, 0x20, 0x200, 0x8)
    for i in range(4):
        rom[0xE30 + 4 * i:0xE34 + 4 * i] = struct.pack("<I", 0xAAAA0000 + i)
        rom[0xE40 + 4 * i:0xE44 + 4 * i] = struct.pack("<I", 0xBBBB0000 + i)
    for i in range(2):
        rom[0xE50 + 4 * i:0xE54 + 4 * i] = struct.pack("<I", 0xCCCC0000 + i)
    # app 0x01 PRE_OS logical desc 0x700 (phys 0x700)
    desc(0x700, 0x3333, 0x4444, 0x300, 4, 4, 0x10, 0x400, 4)
    rom[0x730:0x734] = struct.pack("<I", 0xDDDD0000)
    rom[0x734:0x738] = struct.pack("<I", 0xEEEE0000)
    rom[0x740:0x744] = struct.pack("<I", 0xFFFF0000)
    return rom


class _PmuFakeBar(FakeBar):
    """Hardware-like PMU: CPUCTL start (2) completes mailbox + halts."""

    def __init__(self):
        super().__init__()
        self.mailbox_reply = 0x40007007

    def wr(self, off, val):
        super().wr(off, val)
        if off == du.PASCAL_UNLOCK_PMU_CPUCTL and val == 2:
            self.regs[du.PASCAL_UNLOCK_PMU_MAILBOX0] = self.mailbox_reply
            self.regs[off] = 0x10


class TestPmuUpload(unittest.TestCase):
    def test_plan_parses_expansion_adjusted_ucode_and_descriptors(self):
        rom = bytes(synth_pmu_rom())
        ctx = du._pascal_bios_ctx(rom)
        self.assertEqual(ctx, (0x800, 0x400))
        self.assertEqual(du.pascal_ramcfg_group_count(rom), 4)
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        app = plan["app"]
        self.assertEqual(app["init_addr_pmu"], 0x1111)
        self.assertEqual(app["args_addr_pmu"], 0x2222)
        self.assertEqual(app["boot_addr"], 0xA30)
        self.assertEqual(app["boot_size"], 0x10)
        self.assertEqual(app["boot_addr_pmu"], 0x100)
        self.assertEqual(app["code_addr"], 0xA40)
        self.assertEqual(app["code_addr_pmu"], 0x110)
        self.assertEqual(app["data_addr"], 0xA50)
        self.assertEqual(app["data_addr_pmu"], 0x200)
        self.assertEqual(app["data_size"], 8)
        self.assertEqual((plan["tables_addr"], plan["tables_len"]), (0x400, 0x20))
        self.assertEqual((plan["scripts_addr"], plan["scripts_len"]), (0x480, 0x100))
        pre = plan["preos"]
        self.assertIsNotNone(pre)
        self.assertEqual(pre["init_addr_pmu"], 0x3333)
        self.assertEqual(pre["boot_addr"], 0x730)
        self.assertEqual(plan["devinit_writes"],
                         du._pascal_pmu_upload_writes(app) + 2
                         + du._pascal_pmu_data_writes(0x20) + 2
                         + du._pascal_pmu_data_writes(0x100) + 1)
        self.assertEqual(plan["preos_writes"],
                         du._pascal_pmu_upload_writes(pre))
        self.assertTrue(du._pascal_pmu_contains(plan, 0x4A0, 4))
        self.assertFalse(du._pascal_pmu_contains(plan, 0x4A0, 0x101))

    def test_plan_refuses_bad_entry_or_missing_app(self):
        rom = bytes(synth_pmu_rom())
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_pmu_plan(rom, 0x600)  # outside scripts blob
        bad = bytearray(rom)
        bad[0x100 + 12 + 6 + 1] = 0  # BIT 'p' version 0
        bad[0x100 + 11] = (-(sum(bad[0x100:0x110]) & 0xFF)) & 0xFF
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_pmu_plan(bytes(bad), 0x4A0)
        bad = bytearray(rom)
        bad[0xD0C] = 0x7F  # app 0x04 entry type gone (entry 1 at tbl+12)
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_pmu_plan(bytes(bad), 0x4A0)

    def test_upload_run_writes_expected_pmu_sequence(self):
        rom = bytes(synth_pmu_rom())
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        bar = _PmuFakeBar()
        rep = du._pascal_pmu_upload_run(bar, rom, plan, run_preos=False)
        self.assertEqual(rep["mailbox"], 0x40007007)
        self.assertEqual(rep["cpuctl"], 0x10)
        self.assertFalse(rep["preos_ran"])
        w = bar.writes
        # nouveau pmu_load resets the PMU Falcon before uploading:
        # 0x048 mask clear, 0x014=ffffffff, PMC_ENABLE.PMU pulse, GP102
        # 0x10a3c0 hold/release, scrub wait, 0x084 boot0.
        i = next(i for i, (o, v) in enumerate(w)
                 if o == du.PASCAL_UNLOCK_PMU_IMEMC
                 and v == 0x01000000 | plan["app"]["boot_addr_pmu"])
        prefix = w[:i]
        self.assertIn((du.PASCAL_UNLOCK_PMU_BASE + 0x048, 0), prefix)
        self.assertIn((du.PASCAL_UNLOCK_PMU_BASE + 0x014, 0xFFFFFFFF), prefix)
        self.assertIn((du.PASCAL_UNLOCK_PMC_ENABLE, 0), prefix)
        self.assertIn((du.PASCAL_UNLOCK_PMC_ENABLE,
                       du.PASCAL_UNLOCK_PMC_ENABLE_PMU), prefix)
        self.assertIn((du.PASCAL_UNLOCK_PMU_ENGINE_RESET, 1), prefix)
        self.assertIn((du.PASCAL_UNLOCK_PMU_ENGINE_RESET, 0), prefix)
        self.assertTrue(any(o == du.PASCAL_UNLOCK_PMU_BASE + 0x084
                            for o, _v in prefix))
        self.assertEqual(w[i + 1], (du.PASCAL_UNLOCK_PMU_IMEM_OFFSET,
                                    plan["app"]["boot_addr_pmu"] >> 8))
        self.assertEqual(w[i + 2], (du.PASCAL_UNLOCK_PMU_IMEMD, 0xAAAA0000))
        # code segment uses the secure tag (0x10000000)
        code_hdr = next(v for o, v in w
                        if o == du.PASCAL_UNLOCK_PMU_IMEMC
                        and v & 0x10000000)
        self.assertEqual(code_hdr,
                         0x11000000 | plan["app"]["code_addr_pmu"])
        # boot fields -> DMEMC 0x01000000|data_addr_pmu then two data dwords
        i = next(i for i, (o, v) in enumerate(w)
                 if o == du.PASCAL_UNLOCK_PMU_DMEMC
                 and v == 0x01000000 | plan["app"]["data_addr_pmu"])
        self.assertEqual(w[i + 1], (du.PASCAL_UNLOCK_PMU_DMEMD, 0xCCCC0000))
        self.assertEqual(w[i + 2], (du.PASCAL_UNLOCK_PMU_DMEMD, 0xCCCC0001))
        # tables and scripts payloads are uploaded verbatim
        self.assertIn((du.PASCAL_UNLOCK_PMU_DMEMD, 0x03020100), w)
        self.assertIn((du.PASCAL_UNLOCK_PMU_DMEMD, 0x71717171), w)
        # mailbox kick + pmu_exec sequence
        self.assertIn((du.PASCAL_UNLOCK_PMU_MAILBOX0, 0x5000), w)
        self.assertIn((du.PASCAL_UNLOCK_PMU_BOOTVEC, 0x1111), w)
        self.assertIn((du.PASCAL_UNLOCK_PMU_EXEC_CTL, 0), w)
        self.assertIn((du.PASCAL_UNLOCK_PMU_CPUCTL, 2), w)
        # preos was parsed but not run
        self.assertFalse(any(o == du.PASCAL_UNLOCK_PMU_BOOTVEC and v == 0x3333
                             for o, v in w))

    def test_upload_run_with_preos_executes_preos_app(self):
        rom = bytes(synth_pmu_rom())
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        bar = _PmuFakeBar()
        rep = du._pascal_pmu_upload_run(bar, rom, plan, run_preos=True)
        self.assertTrue(rep["preos_ran"])
        self.assertIn((du.PASCAL_UNLOCK_PMU_BOOTVEC, 0x3333), bar.writes)
        self.assertIn((du.PASCAL_UNLOCK_PMU_IMEMD, 0xDDDD0000), bar.writes)
        self.assertIn((du.PASCAL_UNLOCK_PMU_DMEMD, 0xFFFF0000), bar.writes)

    def test_upload_run_refused_mailbox_stops_before_preos(self):
        rom = bytes(synth_pmu_rom())
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        bar = _PmuFakeBar()
        bar.mailbox_reply = 0x00007000
        with self.assertRaises(du.PascalUnlockError) as cm:
            du._pascal_pmu_upload_run(bar, rom, plan, run_preos=True)
        self.assertIn("refused", str(cm.exception))
        self.assertFalse(any(o == du.PASCAL_UNLOCK_PMU_BOOTVEC and v == 0x3333
                             for o, v in bar.writes))

    def test_probe_expect_refused_returns_mailbox_without_preos(self):
        rom = bytes(synth_pmu_rom())
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        bar = _PmuFakeBar()
        bar.mailbox_reply = 0x00007000
        rep = du._pascal_pmu_upload_run(bar, rom, plan, run_preos=True,
                                        expect_refused=True)
        self.assertEqual(rep["mailbox"], 0x00007000)
        self.assertTrue(rep["refused"])
        self.assertFalse(rep["preos_ran"])
        self.assertFalse(any(o == du.PASCAL_UNLOCK_PMU_BOOTVEC and v == 0x3333
                             for o, v in bar.writes))


class TestReplayOracleHelpers(unittest.TestCase):
    def test_dmem_marker_scan_accepts_reversed_ssrb_marker(self):
        class DmemBar:
            def __init__(self):
                self.mem = {}
                self.addr = 0
                self.data = bytearray(b"SSRB" + bytes(0x50))
            def wr(self, off, val):
                if off == du.PASCAL_UNLOCK_PMU_DMEMC:
                    self.addr = val & ~3
                elif off == du.PASCAL_UNLOCK_PMU_DMEMD:
                    self.mem[self.addr] = val & 0xFFFFFFFF
                    self.addr += 4
            def rd(self, off):
                if off == du.PASCAL_UNLOCK_PMU_DMEMD:
                    return self.mem.get(self.addr, 0)
                return 0
        bar = DmemBar()
        for a in range(0x400, 0x800, 4):
            bar.mem[a] = 0xDEAD5EC2
        for i in range(0, len(bar.data), 4):
            bar.mem[0x48C + i] = struct.unpack_from("<I", bar.data, i)[0]
        res = du._pascal_dmem_find_marker(bar)
        self.assertIsNotNone(res)
        _blob, base, enc, rel = res
        self.assertEqual((base, enc, rel), (0x400, (0, 0), 0x8C))

    def test_dmem_marker_scan_skips_mixed_valid_ffff_and_scrub_words(self):
        # Real GP102 after probe: tables at DMEM 0x4e0 contain valid
        # 0xffffffff entries (0x618..) and untouched slots hold DEAD5EC*
        # scrub fill; neither may abort the 0x400..0x800 BRSS scan.
        class DmemBar:
            def __init__(self):
                self.mem = {}
                self.addr = 0
                self.data = bytearray(b"BRSS" + bytes(0x50))
            def wr(self, off, val):
                if off == du.PASCAL_UNLOCK_PMU_DMEMC:
                    self.addr = val & ~3
                elif off == du.PASCAL_UNLOCK_PMU_DMEMD:
                    self.mem[self.addr] = val & 0xFFFFFFFF
                    self.addr += 4
            def rd(self, off):
                if off == du.PASCAL_UNLOCK_PMU_DMEMD:
                    return self.mem.get(self.addr, 0)
                return 0
        bar = DmemBar()
        # Fill 0x400..0x800 with scrub fill, then place marker + valid
        # 0xffffffff table words.
        for a in range(0x400, 0x800, 4):
            bar.mem[a] = 0xDEAD5EC2
        for i in range(0, len(bar.data), 4):
            bar.mem[0x48C + i] = struct.unpack_from("<I", bar.data, i)[0]
        bar.mem[0x618] = 0xFFFFFFFF
        res = du._pascal_dmem_find_marker(bar)
        self.assertIsNotNone(res)
        _blob, base, enc, rel = res
        self.assertEqual((base, enc, rel), (0x400, (0, 0), 0x8C))

    def test_trailer_location_and_final_image(self):
        rom = bytearray(synth_pmu_rom())
        # Put a non-padding 48 B trailer inside the uploaded scripts blob and
        # give BIT 'I' a script table pointer (entry 0x4A0).
        rom[0x180:0x182] = struct.pack("<H", 0x4F0)
        rom[0x4F0:0x4F4] = struct.pack("<HH", 0x4A0, 0)
        for i in range(48):
            rom[0x4C0 + i] = (i * 7 + 3) & 0xFF
        rom = bytes(rom)
        plan = du._pascal_pmu_plan(rom, 0x4A0)
        du._pascal_validate_trailer_location(rom, 0x4C0, plan, [(0x4A0, 0x4A4)])
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_validate_trailer_location(rom, 0x4C0, plan, [(0x4B0, 0x4D0)])
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_validate_trailer_location(rom, 0x300, plan, [])
        h0 = bytes(range(0x10, 0x20))
        h1 = bytes(range(0x30, 0x40))
        stock = rom[0x4C0:0x4F0]
        du._pascal_validate_oracle_digests(h0, h1, stock)
        with self.assertRaises(du.PascalUnlockError):
            du._pascal_validate_oracle_digests(h0, stock[32:48], stock)
        final, final_plan = du._pascal_build_final_image(
            rom, 0x4C0, h0, h1, 0x4A0, 1, 0x4A0, [(0x4A0, 0x4A4)])
        self.assertEqual(final[0x4C0:0x4D0], h0)
        self.assertEqual(final[0x4D0:0x4E0], h1)
        self.assertEqual(final[0x4E0:0x4F0], h1)
        self.assertEqual(sum(final[0:0x800]) & 0xFF, 0)
        self.assertEqual(final_plan["scripts_addr"], plan["scripts_addr"])
        self.assertEqual(final_plan["scripts_len"], plan["scripts_len"])


class TestPatchImage(unittest.TestCase):
    def test_patch_redirects_and_validates(self):
        rom = synth_vbios()
        st = stock_state()
        patched, rep = du.pascal_patch_image(bytes(rom), st)
        self.assertEqual(rep["entry"], 0x85E1)
        self.assertGreaterEqual(rep["payload_len"], 123)
        # 入口第一条 CALL（原主脚本）被重定向到载荷；载荷先跑
        self.assertEqual(rep["entry_call"], 0x85E1)
        self.assertEqual(rep["orig_entry_target"], 0x8700)
        redirect, _ = du.bip3_decode_step(patched, rep["entry_call"])
        self.assertEqual(redirect["name"], "SUB_DIRECT")
        self.assertNotEqual(redirect["target"], 0x8700)
        # 载荷第一写 = FUSECTRL PD_CTRL（zero-sense 前导）
        lead, _ = du.bip3_decode_step(patched, redirect["target"])
        self.assertEqual((lead["name"], lead["reg"], lead["data"]),
                         ("ZM_REG", du.PASCAL_UNLOCK_FUSECTRL, 0x0400_0000))
        # 熔丝门 + 复解码通过
        self.assertGreaterEqual(rep["histogram"].get("ZM_REG", 0), 14)
        # 校验和已修复：整镜像加性和为 0
        self.assertEqual(sum(patched) & 0xFF, 0)
        # 最后一节以 CALL 顶替的入口 CALL 目标，后跟 DONE 逐层返回
        last_start, last_data = rep["chunks"][-1]
        last_end = last_start + len(last_data)
        self.assertEqual(patched[last_end], 0x5B)
        self.assertEqual(int.from_bytes(patched[last_end + 1:last_end + 3],
                                       "little"), 0x8700)

    def test_patch_refuses_when_no_free_room(self):
        rom = synth_vbios()
        for i in range(0x8710, 0x8800):  # 吃掉全部空闲区
            rom[i] = 0xAA
        with self.assertRaises(du.PascalUnlockError):
            du.pascal_patch_image(bytes(rom), stock_state())


class TestGp107MatrixSlotWidth(unittest.TestCase):
    """PR #653: OPT_TPC_DEFECTIVE 是 3 bit/GPC 槽（GP107），旧 5 bit 误读。"""

    @staticmethod
    def _lines(*args):
        return "\n".join(du.build_pascal_tpc_matrix(*args)["lines"])

    def test_gp107_three_bit_slots(self):
        # GPC1 三只 TPC 全关（0x38 = 0b111000：3-bit 槽 1 = 0b111）
        text = self._lines(GP107, [0, 7], 0b10, 0x38)
        self.assertIn("GPC1", text)
        self.assertIn("0 TPC / 0 SM (GPC disabled)", text)

    def test_gp107_defect_decodes_with_3bit_slots(self):
        # OPT_TPC_DEFECTIVE=0x2 → GPC0 TPC1 DEF（3-bit 槽：0x2 = 0b010）
        joined = self._lines(GP107, [0b010, 0], 0, 0x02)
        self.assertIn("1 protected defect DEF", joined)

    def test_gp106_still_five_bit(self):
        text = self._lines(GP106, [1, 0], 0, 0)
        self.assertIn("total: 9/10 TPC active = 9/10 SM", text)


if __name__ == "__main__":
    unittest.main()
