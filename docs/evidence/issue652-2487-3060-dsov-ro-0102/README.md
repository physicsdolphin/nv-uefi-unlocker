# Issue #652 — RTX 3060 12GB（GA104 `10de:2487`）+ X570S PG Riptide：只读 fuse dump，DSOV=1 墙，2 个 OFF TPC 候选（2027-01-02）

来源：[Issue #652](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/652)（报告者 `VenimK`，2027-01-02T03:06:43Z 提交；原 labels `report`，归档时补 `documentation`, `ampere`, `desktop`；0 条评论；正文英文）。附件 `gpu-unlock-diag-log.txt`（85,969 B）已下载归档。

## 结论先行

- **卡与平台**：GeForce RTX 3060 12GB，**GA104**，`10de:2487`，SUBSYS `40E21458`，BDF `09:00.0`，GDDR6 12 GiB，stock（无 shunt/改卡），VBIOS `94.04.71.40.2F`；AMD Ryzen 9 5900X + ASRock X570S PG Riptide（BIOS `P5.60`，2024-01-19）；Debian 13（trixie），kernel `7.0.12-1-pve`，NVIDIA **595.84**（GSP active）；作为 **Proxmox 上的 LXC 客户机**运行（宿主 `pve`，同 kernel）；单 GPU，无混合输出/eGPU；Secure Boot OFF、CSM 未知、ReBAR active（BAR1 16384 MiB，live_idx 14/14）。
- **只读诊断，无 EFI loader 事务**：报告者仅运行 `python3 tools/diag-unlock.py --fuserows`（无 root）与 `--inventory`；**没有运行 nv-uefi-unlocker loader**；本卡的 SS/FEAT 速度解锁由宿主侧 **Zagitta `gpu_unlock` DKMS** 模块在 initramfs 阶段应用（`gpu_unlock.targets=0000:09:00.0`），不是本工具 loader 读回。
- **系统内读回（只读，`diag-unlock.py`）**：OS 正常、驱动 595.84 加载、GPU 可用；`VERDICT: UNLOCKED (override values live) [speed/SS layer]`；`EN_SW_OVERRIDE 0x820040=1`；`SS0 0x82381c=0x88888888`、`SS1 0x823820=0x00000008`、`READOUT_1 0x823818=0x00000000`；`FEAT_PLM 0x823804=0xffffffff (OPEN)`；TPC 层仍 **14/24 TPC = 28/48 SM**（fused）。
- **TPC/GPC 矩阵**：`GPC0` 4 TPC 全 OFF（整组禁用），`GPC1` 3/4（TPC0 OFF）、`GPC2` 3/4（TPC0 OFF）、`GPC3` 4/4、`GPC4` 4/4、`GPC5` 0/4（TPC0/1/3 OFF，TPC2 `[DEF]`，整组禁用）；`OPT_GPC_DISABLE=0x00000021`（GPC0+GPC5）、`OPT_GPC_DEFECTIVE=0`、`STAT_GPC=0x61`（active 4/6）；`cuts: 2 fuse/OFF, 0 RECONF, 1 protected DEF (GPC5.TPC2), 7 TPC in GPC-disabled rows`；工具标注 **2 个 STATUS-off 且无 DEF/CP 标记的候选 TPC**（`GPC1.TPC0`、`GPC2.TPC0`，仅为实验面，未证明可回收）。
- **熔丝/安全门**：`DSOV bit0 (0x820084)=1` → Goldilocks burn readiness 3/17；`SECURE_FUSE_RESENSE_DIS=1`；`FUSECTRL 0x820000=0xe0040000`（idle）；`FUSEWDATA_PLM 0x8200f4=0xffffff8f`（closed）；ReBAR `BAR1 base=0x7800000000 aperture=16384 MiB live_idx=14 (cap_idx 14/14)`；`RIR: macro read aborted (DEBUGCTRL.RWL did not latch)`，本卡不可用；`Canary: rewritten by a devinit/BIOS pass`（pair 不再匹配 loader 值）。
- **Fuse 指纹（同 die 差分用）**：`PDI=0xe677bcc418498880`；`rows_sha256=10888ac61e3c8acc244d7498e21317bcfee0102237a0c5d90ad3a73d2fe8545e`；`scope=full rows=768 (domain rows 0..575 + tail 0x240..0x33f; two passes match)`；`IFF_RECORD=0x023f021e`；`tail: rows 0x240..0x2ff nonzero (192/192); rows 0x300..0x33f all zero`。
- **上报价值**：GA104（die `0xb74`）同 die fuse 差分对照（832 行捕获、稳定指纹）；`DSOV=1` 墙确认——速度解锁在线而 TPC/SM 数保持 fused（Goldilocks 3/17、`SECURE_FUSE_RESENSE_DIS=1`）；给出 2 个健康 STATUS-off TPC 候选作为后续 OPT/OVR 实验面。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-652-body.md` | 6,084 | Issue 正文全文（英文） |
| `gpu-unlock-diag-log.txt` | 85,969 | 只读 `diag-unlock.py` 完整捕获（inventory + fuse dump） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 限制条件

- `n=1` 单卡，不是规律；`DEF/CP/RECONF=0` 不是无缺陷证明；2 个 OFF TPC 只是潜力面，未证明可回收；28→48 SM 只是上界不是承诺。
- 捕获环境为 **Zagitta `gpu_unlock`**（宿主侧 DKMS 速度解锁），**不是 nv-uefi-unlocker loader**；EFI 阶段未执行（标记 `not verified`）；本 boot 无匹配性能 A/B（此前 `gpu_unlock` 约 46.6 TFLOPS BF16 ≈ 1.73× stock 来自另一环境，标为未验证）。
- RIR 不可用（`DEBUGCTRL.RWL` 未锁存）；canary 被 BIOS/devinit 改写；原始行无厂商 fuse 表可解码行→选项名。
- LXC 客户机/Proxmox 平台；其他卡/主板未验证。

## 关联

- 同 `2487`：#482（只读 14/24 TPC=28/48 SM：GPC0/GPC1 整组禁用 + GPC2.TPC0/GPC3.TPC0 候选，0 DEF/0 RECONF）、D#253（首个 `2487` 实机）、#505（`24dd` 只读）、#514（`249d` GA104 ResenseBlocked）；GA10x OPT 墙：#169/#404/#470/#421。
- 兼容性矩阵：`docs/compatibility{,.en}.md` GA104 节；社区报告：`docs/community-reports{,.en}.md`。
