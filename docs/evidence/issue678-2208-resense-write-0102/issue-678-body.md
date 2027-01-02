### 工具版本 / Tool version

Loader: nv-uefi-unlocker v2.3.0-rc8 — local build from commit ab026a5, + local change: read-only itemisation of the 0x8210xx window in the PLMSCAN RESENSE (PR #1 style, not upstream). ssdiag 0.9.16 built from main (0f4bb89, incl. #638 PRI-ring telemetry). Write-test payloads generated locally with falcgen (SHA-256 in the Raw evidence field).

### GPU 与平台 / GPU and platform

EVGA RTX 3080 Ti FTW3 (GA102 0xb72, 10de:2208, SUBSYS 39673842, BDF 01:00.0), 7 GPC × 6 TPC = 42 TPC / 84 SM full-die. Factory floorsweep is per-TPC: GPC0.TPC0 + GPC1.TPC0 OFF, clean (DEFECTIVE=0, DISABLE_CP=0, RECONFIG=0) → 40/42 TPC = 80/84 SM. VBIOS 94.02.71.80.86, driver 621.47 (LEGACY). Platform: MSI MPG X870E Carbon (MS-7E49), Ryzen 9 9900X3D, Windows 11 26H2. Secure Boot OFF, native ReBAR. Single discrete GPU (+ AMD iGPU), no eGPU.

[inventory-redacted.txt](https://github.com/user-attachments/files/37097137/inventory-redacted.txt)

### 操作过程 / Procedure

Family ga102, V67 transaction mode (unlock family-specific write chain → six-write TPC-edit), marker tx.ini: tpc_unlock = GPC0.TPC0, no tx-relock.txt (gates left open). Boot: Secure Boot OFF → F11 → stick → Space → auto-return. Full power-off between each run.

Three separate runs:

Baseline (read-only, in-OS) — ssdiag --inventory + PRI-ring capture. No write payload.
wt1 — payload: gates + idempotent write 0x82105c = 0x6c.
wt5 — payload: gates + 0x821064 = 1 (0→1), non-idempotent.

Readback taken from the non-blinded PLMSCAN RESENSE + RESENSE-REGS lines. The heavy-secure GA10X-RESENSE probe blinds on every rc8 six-write (it reads 0x821058=0, active_sms=0) — a probe-path artifact, not attributable to the target write; the read-only scan reads true through it (same log: PLMSCAN reads 0x821058=1).

### EFI 执行结果 / EFI execution result

<html>
<body>
<!--StartFragment--><p dir="ltr"><strong>Itemised <code dir="ltr">0x8210xx</code> window (64 words)</strong> — first on a <strong>per-TPC-cut</strong> GA102. <code dir="ltr">readable=34, badf5040=27, badf1100=0</code>. Named: <code dir="ltr">0x821058</code>=<strong>1</strong>, <code dir="ltr">0x821064</code>=<strong>0</strong>. Non-trivial: <code dir="ltr">0x821008=0x40</code>,
<code dir="ltr">0x82105c=0x6c</code>, <code dir="ltr">0x821060=0x0b</code>, <code dir="ltr">0x821094=0x02</code>. Three contiguous words <code dir="ltr">0x821088/8c/90 = 0xbadf510c</code> (client subcode distinct from the 27× <code dir="ltr">0xbadf5040</code>). <strong>No <code dir="ltr">0xbadf1100</code></strong> → nothing absent,
no alternate aperture.</p>

<p dir="ltr"><strong>PRI-ring (#638, <code dir="ltr">0x124054 + 0x800*g</code>)</strong>: <code dir="ltr">GPC0/GPC1 = tpc5</code>, <code dir="ltr">GPC2..GPC6 = tpc6</code> → <strong>40 TPC</strong>,
no <code dir="ltr">0xbadf2020</code> orphan, <code dir="ltr">PRI_RING_TPC_CHECK: MATCH</code>.</p>

<p dir="ltr"><strong>Write-tests:</strong></p>

<div dir="ltr">
run | write | readback | window vs baseline | PRI-ring | verdict
-- | -- | -- | -- | -- | --
wt1 | 0x82105c=0x6c (idempotent) | 0x82105c=0x6c | byte-identical | UNCHANGED | non-disturbance; landed/bounced indistinguishable
wt5 | 0x821064=1 (0→1) | 0x821064=0 | byte-identical | UNCHANGED | BOUNCED

</div>

<p dir="ltr">wt5 on a <strong>verified fresh boot</strong> (payload <code dir="ltr">fnv1a32=0xa5060343</code> ≠ wt1 <code dir="ltr">0x3a9a1512</code>), both non-blinded
reads agreeing at 0. <code dir="ltr">HANDOFF-OUT</code> identical to stock rc8 (<code dir="ltr">ss0=0x88888888</code>, canary intact), clean
FLR, card intact.</p>

<p dir="ltr">→ <strong>Both named registers</strong> of the block reject host writes; block write-blocked in practice,
consistent with the POR lock. <strong>No software lever toward TPC/SM recovery.</strong></p><!--EndFragment-->
</body>
</html>

### 系统内验证 / In-OS verification

Card loads normally under Windows 11 26H2, no Code 12 / Code 43, driver 621.47. Base SS0/SS1 + Quadro active as on every rc8 boot. TPC count unchanged at 40 (PRI-ring read-only, in-OS via ssdiag 0.9.16). Native ReBAR, untouched in these runs. No in-OS perf A/B → not verified (this report is a TPC/resense characterisation, not a functional/perf test).

### 原始证据 / Raw evidence

Attached: loader.log (wt5 boot, itemised) and inventory-redacted.txt.

wt1 payload SHA-256 6d376bd45a46f07991b3d52481e569ad961eef54178c465f41b358e7b99de287, log fnv1a32=0x3a9a1512.
wt5 payload SHA-256 4c0297855d914d03abb1b24fa6b96b15d6198e46e67150d83b5b5e3a4ea90265, log fnv1a32=0xa5060343.

Redacted: machine-unique identifiers from the inventory (disk GUIDs, MBR-SIG, USB4 instances). Optional triage accelerator attached: compat-profile.json (collect_compat.py --redact-local, text-only parse, no hardware touched).

[wt5_loader_scan_context.json](https://github.com/user-attachments/files/37097209/wt5_loader_scan_context.json)
[wt5_loader_scan.csv](https://github.com/user-attachments/files/37097210/wt5_loader_scan.csv)
[wt1_loader_scan_context.json](https://github.com/user-attachments/files/37097211/wt1_loader_scan_context.json)
[wt1_loader_scan.csv](https://github.com/user-attachments/files/37097212/wt1_loader_scan.csv)
[wt1_loader.log](https://github.com/user-attachments/files/37097207/wt1_loader.log)
[wt5_loader.log](https://github.com/user-attachments/files/37097213/wt5_loader.log)
[parse_loader_log.py](https://github.com/user-attachments/files/37097214/parse_loader_log.py)
[probe_windows.csv](https://github.com/user-attachments/files/37097208/probe_windows.csv)

[compat-profile.json](https://github.com/user-attachments/files/37097221/compat-profile.json)


### 性能对比 / Performance comparison

_No response_

### 限制条件与相关记录 / Limitations and related reports

Only the 2 named registers were write-tested end-to-end: 0x821064 (wt5, 0→1, distinguishable, bounced) and 0x821058 (heavy-secure clear, rejected). "Block write-blocked" is inferred from those two + the 27 protected words + the POR gate — the unnamed readables (0x821008 / 0x821060 / 0x821094) were not each non-idempotently write-tested.
wt1 is a non-disturbance result, not a per-register write characterisation: an idempotent write leaves the scan unchanged whether it lands or bounces, and the probe blinding masks any per-write side-effect.
0x821064 is not the resense gate (0x821058 is); even a landing would not have been a TPC unlock.
Related: #169 (GA10x diagnostics), #470, #421 / #404 (GA102 ResenseBlocked).
What this adds: first itemised 0x8210xx window + first PRI-ring map on a per-TPC-cut GA102 (not whole-GPC), plus direct readback-confirmed write-rejection evidence on the two named registers.