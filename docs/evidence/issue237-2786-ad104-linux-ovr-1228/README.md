# Issue #237 评论 8157925166 — ASUS AD104 RTX 4070（`2786`）Linux/CachyOS：OVR 回收 GPC0.TPC0（46→48 SM）且保留完整 Tensor 解锁；附 Linux 备锁五坑

来源：[Issue #237 评论 8157925166](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-8157925166)（报告者 `Malik-Hibban`，2026-12-28T17:06:08Z）
前序：[Issue #237 评论 7922354940](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237#issuecomment-7922354940)（同一报告者的 Windows 621.47 冷启报告）
归档日期：2026-12-29

## 结论先行

- **ASUS GeForce RTX 4070 12 GB（AD104 A1，`10de:2786`，SUBSYS `1043:88e0`，VBIOS `95.04.3E.80.75`）在 Linux（CachyOS，内核 `7.4.0-6-cachyos`）+ NVIDIA Open Kernel Module `620.85.02` 上完成 OVR 回收：`GPC0.TPC0` plain `[REC]` → active，`46 → 48 SM`（24/30 TPC = 48/60 SM）**，同时保留完整 Ada Tensor speed-select 解锁（`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、`READOUT_1=0`、`VERDICT: UNLOCKED`）。
- 这是本仓记录中**首个 Linux AD104 OVR 现场成功**，也是首次在 AD104 上以 `diag-unlock.py --ovr-race --sync-wpr` 默认 AD103 时序（`T_gsp+335 ms` drop / `WPR1-lock+1 ms` restore）命中：报告者称硬件 race 在 `SCHED_FIFO:80` / `nice=-20` 下**第 1 次**即 `RESULT=RACE-OK`，drop→WPR1-lock margin **11.259 ms**，最终驱动绑定 `nvidia`，无 Xid。
- 与前序 Windows 路径不同，本条是 **Linux `gpu-unlock` 1.3.4 kmod + 单字补丁 v67 载荷**：未使用 UEFI loader、未改 initramfs/`/lib/firmware`/VBIOS；`nv-uefi-unlocker @ 3e27d35` 仅用于 `diag-unlock.py` 与只读/后读回。`RECONFIG_PLM (0x8200d8)=0xffffffff` 在 AD104 A1 上再次证实**经 PCIe FLR 存活**，且与 FEAT/SS 解锁并存。
- **本条最有实操价值的部分是 Linux 侧备锁五坑**：CachyOS/Arch 上让 `nvidia` 在 race 前保持未加载比 race 本身难得多——报告者为此经历 **4 次冷重启**，发现 `firmware_class.path` 0 字节写无效、`module_blacklist=` 造成整 boot `EPERM`、setuid `nvidia-modprobe` / `plasmalogin` / `openrgb` 的 `libnvidia-api` 隐蔽自动加载、CachyOS 运行期 `softdep amdgpu post: nvidia`、以及 **kmod 34.4 对带内嵌 `softdep: pre:` 模块忽略 `install <mod> /bin/false`**；最终以 `alias <mod> off` + `blacklist <mod>` 成功封死并在第 5 次启动后从 KDE Plasma 桌面终端一次命中。
- 证据等级：**报告者内联完整关键日志 + 定量 CUDA/内存/SM 校验结果**；评论**无文件附件**（无原始 `loader.log`、无完整 race/ssdiag 输出文件、无截图）。数值与步骤可复核，但为单机单卡单次 race，无锁定态性能 A/B、无 S3/S4/长稳。

## 平台与身份

| 项 | 值 |
| --- | --- |
| 报告者 | `Malik-Hibban` |
| GPU | ASUS GeForce RTX 4070 12 GB，AD104 A1，PCI `10de:2786` rev `a1`，`PMC_BOOT_0=0x194000a1`，SUBSYS `1043:88e0`，VBIOS `95.04.3E.80.75`（报告者更正此前 AIB 品牌笔误） |
| 主机 / 平台 | CachyOS，内核 `7.4.0-6-cachyos`，`CONFIG_IO_STRICT_DEVMEM=y`；AMD Ryzen 5 9600X；ASUS PRIME X870-P WIFI（BIOS `1816`）；32 GB DDR5；Limine `12.12.0` |
| 显示拓扑 | Wayland/KDE 运行在 AMD iGPU `amdgpu` HDMI 上；RTX 4070 headless，未绑定显示输出 |
| 驱动 / 软件 | NVIDIA Open Kernel Module `620.85.02`（GSP `620.85.02`）；CUDA `13.5`（`V13.5.79`）；`gpu-unlock` `1.3.4` DKMS；`nv-uefi-unlocker @ 3e27d35`（`diag-unlock.py`） |
| 范围 | 仅 `GPC0.TPC0`（`--gpc 0 --ovr-mask 0x1`）；GPC4（`OPT=0x3f`，晶圆缺陷 `GPC4.TPC3`：`DEF=0x8`/`CP=0x8`）严格未动；时钟/电压/200 W 功耗墙全部 stock；无 UEFI、initramfs、`/lib/firmware` 或 VBIOS 修改 |

## 基线、载荷与 FLR 后状态

冷态只读 BAR0（`iomem=relaxed`，GPU unbound）：

- `GPC0.TPC0` 为 `[REC]`：`OPT 0x820760=0x0`、`RECONF 0x820788=0x1`、`DEF 0x8205c8=0x0`、`DISABLE_CP 0x820230=0x0`、`OVR 0x820a40=0x0`、`STATUS_OPT_TPC_GPC0 0x820c38=0x1`；
- `RECONFIG_PLM 0x8200d8=0xffffff8f`；`WPR2_HI 0x1fa828=0x0`。

隔离的单字 `v67` 载荷补丁（不改 `/lib/firmware` 或内核模块）：

- 复制 `v67-ad102-610.43.03-four-plm.bin`（64,000 B）到独立测试 firmware 目录，仅改 `<I` 目标寄存器地址偏移 `0xf984`：原本 `0x009a0148`（可选 `FBPA_PLM`，`gpu-unlock 1.3.4` 中 `required=false`）→ `0x008200d8`（`RECONFIG_PLM`，写值保持 `0xffffffff`）。
- 将 `/sys/module/firmware_class/parameters/path` 指向该隔离目录，重载**未修改**的 `gpu_unlock`（`targets=0000:01:00.0 ad104_experimental=1`），随后立即清除 `firmware_class.path`。
- 读回确认 `RECONFIG_PLM 0x8200d8=0xffffffff` **经 PCIe FLR 存活于 AD104 A1**，同时 `FEAT_PLM 0x823804=0xffffffff`、`SS0 0x82381c=0x88888888`、`SS1 0x823820=0x8`、`READOUT_1 0x823818=0x0`（`VERDICT: UNLOCKED`）、`WPR2_HI=0x0`。

## OVR race（Linux `diag-unlock.py`）

命令：

```bash
python3 tools/diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr --gpc 0 --ovr-mask 0x1 \
  --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'
```

内联日志（报告者原文）：

```text
PHASE 1 arm: GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 -> OK
[+424.111ms] WPR sync reg(0x1fa814) 0x08000000 -> 0x08000e00
[+528.137ms] T_gsp DETECTED: READ(0x1fa814)=0x08000800 WRITE(0x1fa818)=0x08000800
[+863.145ms] PHASE 2 drop (T_gsp+335.009ms): GPC0 OVR <- 0x0 readback=0x00000000 STATUS=0x00000001 OK
[+874.396ms] WPR1 LOCK DETECTED: READ(0x1fa814)=0x08000880 WRITE(0x1fa818)=0x08000880 (drop->lock margin 11.259ms)
[+875.403ms] PHASE 3 restore (WPR1-lock+1.008ms): GPC0 OVR <- 0x1 readback=0x00000001 STATUS=0x00000000 OK
[+1162.565ms] trigger exit: exit=0
final: OVR=0x00000001 STATUS=0x00000000 PMC_BOOT_0=0x194000a1 OK
final driver binding: nvidia
ovr-race: RESULT=RACE-OK
```

- 默认 AD103 WPR-sync 时序在 AD104 上原样命中；报告者使用 `SCHED_FIFO:80` / `nice=-20`，一次成功。
- Phase 2 drop→锁 margin 11.259 ms；Phase 3 restore 在锁后 +1.008 ms。

## 后读回与 CUDA / 性能验证

后态只读 BAR0（`diag-unlock.py`）：

- `GR_GPC_WINDOW`: `[5, 6, 6, 6]` → **`[6, 6, 6, 6]`**；`GR_UNIT_TPC sum=24`；**`24/30 TPC = 48/60 SM`，`MATCH`**；
- `RECONFIG_PLM 0x8200d8=0xffffffff`、`GPC0_OVR 0x820a40=0x00000001`、`STATUS_OPT_TPC_GPC0 0x820c38=0x00000000`；
- Tensor 解锁并存：`FEAT_PLM 0x823804=0xffffffff`、`SS0 0x82381c=0x88888888`、`SS1 0x823820=0x00000008`、`READOUT_1 0x823818=0x00000000`（`VERDICT: UNLOCKED`）；
- `DynamicPowerManagement: 0`；`journalctl -b -k` 中 **0 条 NVIDIA Xid**。

CUDA `%smid` / `%nsmid` + INT32/FP32 正确性内核（同一用户态二进制）：

| 运行 | `multiProcessorCount` | `%nsmid` | distinct `%smid` | Blocks/SM | Total blocks / threads | INT32 / FP32 err | Xid |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 46-SM baseline (`2944`) | 46 | 46 | 46（`0..45`） | 60–68 | 2,944 / 94,208 | 0 / 0 | 0 |
| **48-SM unlocked (`2944`)** | **48** | **48** | **48（`0..47`）** | **58–64** | **2,944 / 94,208** | **0 / 0** | **0** |
| **48-SM unlocked (`3072`)** | **48** | **48** | **48（`0..47`）** | **61–66** | **3,072 / 98,304** | **0 / 0** | **0** |

稳定态 `8192³` cuBLAS + 11.93 s 满载 48-SM soak（stock 200 W 墙，`2715 MHz` / `10251 MHz`，`190–192 W`，峰值 `68.2 °C`）：

- Pedantic IEEE FP32 GEMM：**24.04 TFLOPS**（`max_abs_err=0`）；
- Dense FP16 Tensor（FP32 accum）：**93.00 TFLOPS**（`max_abs_err=0`）；
- Dense FP16 Tensor（FP16 accum）：**102.50 TFLOPS**（`max_abs_err=0`）；
- FP16(FP32-acc) / FP16(FP16-acc) 比例 **0.907**（报告者对照：stock consumer Ada 该比例约 `0.50`，0.907 佐证 Tensor speed-select 解锁与 48 SM 同时生效）；
- 48-SM INT32 + FP32 + shared-memory soak：`1,800` 轮 × `6,144` blocks × `256` threads × `4,096` iters = **11,059,200 blocks**；`active_sms=48/48`，**每个 SM 恰好 230,400 blocks（`min=max=230,400`）**，**0 errors、0 NVIDIA Xid**。

## Linux / CachyOS 备锁五坑（本条重点）

报告者总结：硬件 race 本身只用了 **1 次**；让 Linux 用户态在 race 前不偷偷加载 `nvidia` 花了 **4 次冷重启**。

### 坑 1：`firmware_class.path` 忽略 0 字节写入

- `printf '' > /sys/module/firmware_class/parameters/path` 静默无效，自定义路径仍处于激活状态；
- 必须写入单个换行才能清除：`printf '\n' > /sys/module/firmware_class/parameters/path`。
- 这是载荷暂存/清理链路上的隐蔽状态残留：脚本以为清掉了，下一次加载仍命中隔离目录。

### 坑 2：`module_blacklist=`（下划线）与 `modprobe.blacklist=`（点号）不同

- 第一次冷启使用内核参数 `module_blacklist=nvidia,...` 后，内核在整个 boot 期间拒绝 `modprobe -C /dev/null nvidia` 并返回 **`EPERM`**，连正常 trigger 路径也无法加载驱动；
- 应使用 `modprobe.blacklist=...`（点号），配合 `/etc/modprobe.d/` 的 `alias <mod> off` + `blacklist <mod>`；
- 这次失败 dry run 仍留下两项正面读回：`RECONFIG_PLM` 经 FLR 存活，且 `PHASE 1 arm: GPC0 OVR <- 0x1` 在活的 AD104 硅片上将 `STATUS` 由 1 翻到 0。

### 坑 3：三种自动加载器绕过 `modprobe.blacklist=`（或被其忽略）

1. **plasmalogin / kwin_wayland（reboot #2）**：桌面会话加载 NVIDIA EGL/GL 库时，直接按模块名调用 setuid `/usr/bin/nvidia-modprobe`；`modprobe.blacklist=` 只过滤 alias 查找，挡不住这种直接按名加载。
2. **openrgb（reboot #3）**：以 `systemd.unit=multi-user.target` 启动到 TTY1 时 `nvidia_modeset` 未加载，但开机 8 s 后 `nvidia` 仍被拉入；`journalctl` 定位到开机 oneshot 运行的 `openrgb`（设置 Kingston DDR5 内存 RGB）。`openrgb` dlopen `libnvidia-api.so.1`（`nvapi_QueryInterface`），后者调用 `nvidia-modprobe`。
3. **systemd-udevd / CachyOS 运行期 softdep（reboot #4）**：临时 `install ... /bin/false`（未加 `blacklist`）被 `systemd-udevd`（`libkmod`）忽略；同时 CachyOS 运行期 `/run/modprobe.d/30-amdgpu-load-reorder.conf` 带 `softdep amdgpu post: nvidia nvidia_drm nvidia_modeset nvidia_uvm`，`amdgpu` 加载后紧接着把 `nvidia` 拉入。

### 坑 4：kmod 34.4 对带内嵌 `softdep: pre:` 的模块静默忽略 `install <mod> /bin/false`

- 即使**同时**配置 `blacklist` 和 `install ... /bin/false`，`nvidia_modeset`/`nvidia_drm`/`nvidia_uvm` 被挡住，**`nvidia` 仍然加载**；
- 用 `modprobe -D` 在 `nvidia` 与一个未加载的 stock 内核模块（`lrw`）上复现：`kmod 34.4` 中满足 `depends: ""` 且模块内嵌 `softdep: pre:` 的模块（`nvidia.ko.zst` 内嵌 `softdep: pre: ecdh_generic ...`）会静默忽略 `install <mod> /bin/false`，dry-run 仍输出 `insmod`；
- 因此 `install nvidia /bin/false` 在这类发行版/kmod 组合上不能作为可靠封锁手段。

### 坑 5：最终有效封锁（reboot #5 直接进 KDE Plasma Wayland）

- 临时 `/etc/modprobe.d/` 文件对以下模块全部写 **`alias <mod> off` + `blacklist <mod>`**：`nvidia`、`nvidia_modeset`、`nvidia_drm`、`nvidia_uvm`、`nouveau`、`char-major-195-*`；
- 另建临时 Limine 启动项，带 `iomem=relaxed modprobe.blacklist=...`（与 `CONFIG_IO_STRICT_DEVMEM=y` 主机上的 BAR0 访问配套）；
- 重启前用 `modprobe -D` 验证：全部 6 条 normal path 均 0 个 `insmod`，而 `modprobe -C /dev/null` 仍能干净解析 `nvidia.ko.zst` 与 `nvidia-uvm.ko.zst`（保证 trigger 可按需加载）；
- 第 5 次冷启直接进入 KDE Plasma（AMD iGPU 显示），0 个 NVIDIA 模块加载；从**普通桌面终端**执行载荷/FLR/race 三步，首轮 `RESULT=RACE-OK`（margin 11.26 ms），48 SM + 完整 Tensor 吞吐验证通过。

### 与本仓工具的衔接

根据本条实操反馈，`tools/diag-unlock.py` 已加 Linux `--ovr-race` 预检（在 BAR0 访问/任何写之前）：

- `/proc/modules` 中存在 `nvidia`/`nvidia_*`/`nvidia-*` 即拒绝并给出卸载/黑名单建议；
- 目标 PCI 设备仍绑定驱动（如 `pci-stub`）即拒绝并给出 unbind 命令；
- `/proc/cmdline` 含 `module_blacklist=` 的 nvidia 模块即拒绝并解释整 boot `EPERM`；
- `/sys/module/firmware_class/parameters/path` 非空时给出警告（提示用换行清除，0 字节写无效）；
- 在首次 OVR 写前再次复查模块/绑定状态，防止启动预检后到写前被自动加载器抢先；
- race 结束若最终驱动绑定不是 `nvidia` 则警告，提示检查 dmesg/`nvidia-smi`，不把 `RACE-OK` 当驱动接管证明。
- 文档字符串与 `--trigger-cmd` 帮助同步写入上述 CachyOS/Arch 备锁要点。

## 判读与限制

1. **首个 Linux AD104 OVR 成功记录**：在 CachyOS + 620.85.02 Open Kernel Module 上，通过 `gpu-unlock 1.3.4` + 单字补丁 v67 载荷 + `diag-unlock.py --ovr-race --sync-wpr` 回收 `GPC0.TPC0`，46→48 SM，且 Tensor 解锁并存。后读回、CUDA SM 枚举/执行、cuBLAS 精度/吞吐与 11.93 s 满载 soak 相互吻合。
2. **不是 UEFI loader 验证**：报告者明确走 Linux kmod 路线，未修改 UEFI/initramfs/`/lib/firmware`/VBIOS；`nv-uefi-unlocker` 在本条仅作为 `diag-unlock.py` 工具。因此本条不构成 UEFI loader 在 AD104 上的新验证，但直接验证了共享的 `diag-unlock.py` Linux race 路径与 AD104 `RECONFIG_PLM` FLR 存活特性。
3. **单卡单机单次**：仅一张 ASUS 4070（`2786`），仅 `GPC0.TPC0` 一个 plain `[REC]`；GPC4 的 `OPT=0x3f`/DEF/CP 与 `200 W` stock 墙未动。报告未提供 46-SM 同条件性能 A/B（仅 SMID 校验），故不能给出性能提升倍数；0.907 的 Tensor 比例是解锁态一致性证据，不是相对 stock 的 A/B。
4. **证据附件缺失**：评论只有内联关键日志和表格，无原始完整 `loader.log`、`ssdiag` 全文、CUDA 源码/CSV/截图附件。报告者对 race 日志的摘录足够关键，但无法逐条复核完整输出。
5. **持久性范围**：验证了 `RECONFIG_PLM` 经 PCIe FLR 存活；未测 S3/S4、断电重放、重启后的重放流程、长稳（soak 仅 11.93 s）与驱动重载/升级；Linux 侧依赖每次启动重新加载 kmod/载荷与重做 race，不是永久刷写。
6. **Linux 备锁建议的适用边界**：五坑来自 CachyOS/Arch + kmod 34.4 + Limine + KDE/plasmalogin + openrgb 的具体组合；其他发行版的 systemd/udev/显示管理器/自动加载器仍需以 `cat /proc/modules | grep '^nvidia'` 实测为准。临时启动项与 `/etc/modprobe.d/` 修改应在完成后清理。

## 关联

- 同 issue 的 Windows AD103 OVR 现场：[issue237-2705-ovr-race-1228](../issue237-2705-ovr-race-1228/README.md)、[issue237-2689-gpc8-ovr-race-1228](../issue237-2689-gpc8-ovr-race-1228/README.md)
- 双切口 AD103 OVR：[d358-2704-4080-ovr-2cut-1228](../d358-2704-4080-ovr-2cut-1228/README.md)
- Linux AD103 OVR 前序完整验证：[ad103-4080-ovr-race-1228](../ad103-4080-ovr-race-1228/README.md)（Arch CachyOS，Linux GSP-RM 路径）
- 机制与高 GPC 地址表：[cmp-fuse-shadow.md](../../cmp-fuse-shadow.md) §13
- 工具与测试：`tools/diag-unlock.py`、`tools/tests/test_diag_unlock_ovr.py`
- 文档更新：`docs/community-reports{,.en}.md`、`docs/compatibility{,.en}.md`（AD104 节）、`docs/cmp-fuse-shadow.md` §13
