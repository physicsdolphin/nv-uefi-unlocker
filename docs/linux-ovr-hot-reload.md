# Linux 热解锁工作流：loader 之后让 CUDA/NVML 认到全部 TPC（issue #555）

[中文](linux-ovr-hot-reload.md) · 适用：Ada（AD10x）plain `[REC]` TPC 切割 + EFI loader（rc6+ 四写载荷）已打开
`FEAT_PLM / RECONFIG_PLM` 的机器。首例：AD107 RTX 4050 Laptop（`10de:28a1`）20→22 SM / 2816 CUDA。

## 为什么 loader 之后 CUDA 仍只认 20 SM

loader 在固件阶段打开的 PLM 门（`FEAT_PLM=0xffffffff`、`SS0=0x88888888`、`SS1=0x8`、
`RECONFIG_PLM(0x8200d8)=0xffffffff`）是 AON 的，FLR/SBR 均存活；但 **TPC RECONF 的
OVR 覆盖必须发生在 nvidia 驱动（GSP）枚举拓扑的窗口内**（三阶段 sandwich，见
`--ovr-race`）。驱动在 boot 时正常加载后按 stock 拓扑（10/12 TPC）完成枚举，之后
寄存器层改 OVR 不会让 CUDA/NVML 重新数 SM。因此 Linux 侧需要：卸载驱动 → 复位 →
重跑 race 让驱动按 11 TPC 重新枚举。

## 完整流程（同一 boot 内）

1. **停掉会拉回 nvidia 的服务**（关键坑）：`display-manager`、`ollama` 等占用者，以及
   `nvidia-cdi-refresh.path` / `nvidia-cdi-refresh.service`、`nvidia-powerd`。
   `nvidia-cdi-refresh.service` 常因 `nvidia-ctk cdi generate` 失败处于
   `Restart=on-failure` 循环，每次重启都执行 `--load-kernel-modules` 把 nvidia 拉回来，
   导致 race preflight 报 `NVIDIA kernel module(s) already loaded ... bound to driver 'nvidia'`
   并 REFUSED。**preflight 看到该循环应先停服务再重试。**
   `echo on > /sys/bus/pci/devices/<BDF>/power/control` 关掉 RTD3。
2. **卸载模块**（无需先 unbind，内核卸载时自动解绑）：
   `modprobe -r nvidia_uvm nvidia_drm nvidia_modeset nvidia`。
3. **PCIe secondary bus reset**（必须在模块卸载后做；AON PLM 状态存活）：
   ```
   echo bus     > /sys/bus/pci/devices/<BDF>/reset_method
   echo 1       > /sys/bus/pci/devices/<BDF>/reset
   echo default > /sys/bus/pci/devices/<BDF>/reset_method
   ```
4. **恢复 PCI command 寄存器**：驱动卸载会把 `0x04` 清到 `0x0003`（Memory Space +
   Bus Master 被清），BAR0 读全 F、race 报 `BAR0 reads all ones`。写回：
   `setpci -s <PCI addr> 04.w=0007`。
5. **清掉上次 race 残留的 OVR**（GPC0..2：`0x820a40/44/48`，非 0 就写 0），否则
   plan 阶段 REFUSED `already overrides RECONF bits`：
   `diag-unlock.py --bdf <BDF> --target-offset 0x820a40 --value 0`。
6. **race**：
   ```
   diag-unlock.py --bdf <BDF> --ovr-race --sync-wpr --sync-timeout-ms 20000 \
       --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'
   ```
7. **按序加载完整栈**（#237 顺序）：`nvidia` → `nvidia_modeset` → `nvidia_uvm` →
   `nvidia_drm modeset=1 fbdev=1`，然后恢复 `power/control` 与 display-manager。

## 对照判据

- SBR 后 diag 仍应报 `VERDICT: UNLOCKED`（AON 存活）；跳过 SBR 时驱动重绑后
  CUDA 仍认 stock SM——SBR 是让 GSP 重新走拓扑枚举的必要步骤。
- 成功后 `GR_UNIT_TPC sum=11`、CUDA `multi_processor_count=22`。

## 关联

- Linux OVR 先例与机制：[issue391-ad106-2805-linux-ovr](evidence/issue391-ad106-2805-linux-ovr/README.md)（#391）
- AD104 Linux 先例：[issue237-2786-ad104-linux-ovr-1228](evidence/issue237-2786-ad104-linux-ovr-1228/README.md)
- `_bound_driver_name()` 修复：PR #392
- SBR 与 AON 存活：[RELEASE-NOTES-2.3.0-rc6](../release/RELEASE-NOTES-2.3.0-rc6.md)