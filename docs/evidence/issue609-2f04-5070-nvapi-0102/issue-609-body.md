### 工具版本 / Tool version

own software for NVAPI readings andfor static analysis

### GPU 与平台 / GPU and platform

| Component | Details |
| --- | --- |
| GPU | MSI GeForce RTX 5070 Ventus 2X, GB205, 12 GB GDDR7 |
| PCI ID / subsystem | `10DE:2F04` / `1462:5323` |
| VBIOS | `98.05.4A.00.11` |
| OS | Windows 11 26H2 x64, build `26300.10251` |
| NVIDIA driver | `621.47` |
| CPU | AMD Ryzen 7 5700X3D |
| Motherboard | ASUS TUF GAMING B550M-PLUS, BIOS `3636` |
| Secure Boot | Enabled |



### 操作过程 / Procedure

1. I ran `ssdiag --dry-run` for inventory. It classified GB205 as out of scope and reported that nothing was loaded or written.
2. In Windows, I used own software to query the undocumented NVAPI entries identified as `GetGPCMask` and `GetTPCMaskOnGPC`.
3. I queried GPCs 0 through 4 in pass A and 4 through 0 in pass B. Scout used different initial values for the output word in each pass.
4. I used own software to inspect the local NVAPI implementation without calling either private getter again.

I made no firmware changes and attempted no unlock. Yet.

### EFI 执行结果 / EFI execution result

Not tested. I ran the diagnostics entirely within Windows. No EFI loader was used, so there is no `loader.log`.

### 系统内验证 / In-OS verification

**Both passes returned GPC mask `0x1F` and identical per-GPC results.** GPC 0 was the only group with a clear bit among the five positions, at bit 0.

| GPC | Pass A | Pass B | Set bits |
| --- | --- | --- | --- |
| 0 | `0x1E` | `0x1E` | 4 |
| 1 | `0x1F` | `0x1F` | 5 |
| 2 | `0x1F` | `0x1F` | 5 |
| 3 | `0x1F` | `0x1F` | 5 |
| 4 | `0x1F` | `0x1F` | 5 |

If each set bit represents an active TPC, the total is **24 TPCs**, consistent with the 48 SMs reported by CUDA and 6,144 CUDA cores reported by NVAPI. An earlier CUDA scheduling test also found five groups of 8, 10, 10, 10 and 10 SMs. The eight-SM group had affinity label 0.

### 原始证据 / Raw evidence

These are excerpts from my Windows console logs. I only ran `ssdiag` in dry-run mode, so I have no hardware register dump from this card.

<details>
<summary>own software — both NVAPI passes</summary>

```text
MASK RESULTS   |   experimental, assuming five active-high bits
  A  GPC mask         0x1F
  A  TPCs on GPC 0    0x1E
  A  TPCs on GPC 1    0x1F
  A  TPCs on GPC 2    0x1F
  A  TPCs on GPC 3    0x1F
  A  TPCs on GPC 4    0x1F
  B  GPC mask         0x1F
  B  TPCs on GPC 4    0x1F
  B  TPCs on GPC 3    0x1F
  B  TPCs on GPC 2    0x1F
  B  TPCs on GPC 1    0x1F
  B  TPCs on GPC 0    0x1E
  Repeated 5-group result, 24 set bits total, consistent with 48 SMs.
  Candidate in returned numbering: GPC index 0, clear TPC bit 0 (zero-based).
```

</details>

<details>
<summary>own software — static request comparison</summary>

```text
REQUEST COMPARISON   |   same helper and buffer argument, static only
  input2 = possible 32-bit copy of getter argument 2 before the call
  preceding = immediately before the word later copied to the output
  H2  TPC output one word later: observed   preceding input at matching position: observed
      G/T ID pair at corresponding layouts: unseen   controls share destination: yes
      preceding input in GPC getter: unseen   public comparisons: unseen   public IDs: -
  A matching layout cannot identify a physical TPC. Unseen means inconclusive.
  Stores may only initialize a word. Proximity does not prove a producer.
```

</details>

<details>
<summary>ssdiag 0.9.14 — dry-run excerpts</summary>

```text
GPU 1: NVIDIA GeForce RTX 5070
GPU 1 PCI: 10de:2f04 SUBSYS 53231462 BDF 07:00.0
GPU 1 family: outside the tu10x/ga10x/ad10x families - OUT-OF-SCOPE
GPU 1 VBIOS: 98.05.4a.00.11 (nvapi)
```

```text
DRY-RUN: 1 NVIDIA range set(s) discovered, nothing was loaded or written
```

</details>

### 性能对比 / Performance comparison

Not tested. I only measured topology. There was no before-and-after configuration to benchmark.

### 限制条件与相关记录 / Limitations and related reports

**Does the Windows per-GPC mask preserve physical TPC bit positions on GB205?**

The [GB205 sample from issue #237](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/evidence/issue237-0821-batch/README.md) is a different RTX 5070 with subsystem `1043:89E7` and driver `617.42`. Its [archived dump](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/docs/evidence/issue237-0821-batch/5070_dump.txt) uses the opposite bit convention. Applying `(~value) & 0x1F` gives the same five masks I saw on my MSI card.

| GPC | Archived byte | Converted | My NVAPI result |
| --- | --- | --- | --- |
| 0 | `0xE1` | `0x1E` | `0x1E` |
| 1–4, each | `0xE0` | `0x1F` | `0x1F` |

The static comparison is consistent with a GPC index followed by a result word. I couldn't verify the underlying RM command or whether the driver remaps the bits. The two cards could also share the same factory configuration. These readings don't establish fuse state, block health or unlockability.

Does anyone already have **both NVAPI masks and hardware topology readings from the same GB205 card**, especially one with a different clear bit or a different short GPC? That would help distinguish physical numbering from a driver convention.
