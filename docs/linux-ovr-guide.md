# AD107（RTX 4050 Laptop）与 AD10x 的 Linux OVR 解锁指南

[English](linux-ovr-guide.en.md) · [FAQ Linux OVR 操作流程](faq.md#ovr-linux)

> **状态**：已在 RTX 4050 Laptop（10de:28a1，AD107）上验证 — Ubuntu 26.04，kernel 7.0，驱动 620.85.02  
> **Issue**：[#555](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555) | **PR**：[#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556)
>
> **先读这里**：PR #556 合入后，`--ovr-race` **本身就是**完整的 Linux OVR 事务——停掉 GPU 服务/容器与 `/dev/nvidia*` 占用者、卸载模块、执行 SBR、修复 PCI CMD、跑定时三明治、重载驱动栈并验证 `VERDICT: UNLOCKED` + CUDA SM + NVML cores + Xid，一条命令完成（细节见 [FAQ](faq.md#ovr-linux)）：
>
> ```bash
> sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr
> ```
>
> 下面的手动步骤记录的是 **#555 中实际执行并验证过的流程**——保留用于理解原理、排障，以及自动化路径不可用的主机。SBR 与 FLR 的机制差异见 [Linux OVR 热重载：机制与 #555 实测证据](linux-ovr-hot-reload.md)。

---

## 前置条件

| 组件 | 要求 |
|------|------|
| **GPU** | AD107 移动端（RTX 4050/4060 Laptop）或有 TPC 余量的 AD10x 桌面卡 |
| **工具** | nv-uefi-unlocker v2.3.0-rc7+ |
| **系统** | Linux（实测 Ubuntu 26.04，kernel 7.0+） |
| **驱动** | NVIDIA 620.85.02+（560+ 系列） |
| **内核配置** | `CONFIG_STRICT_DEVMEM=n`，或以 `iomem=relaxed` 启动 |
| **Secure Boot** | **关闭**（UEFI loader 执行的前提） |

---

## 硬件拓扑检查

开始前先确认 GPU 有可解锁的 TPC：

```bash
# 安装 diag-unlock.py 依赖
pip3 install pynvml python-nvml  # 或使用系统包

# 运行硬件清点
python3 tools/diag-unlock.py --inventory
```

**RTX 4050 Laptop（10de:28a1）的预期输出**：
```
GPU: 10de:28a1 (AD107)
TPC: 10/12 active (20/24 SM)
OPT_TPC_DEFECTIVE: 1
Theoretical max: 11/12 TPC = 22 SM = 2816 CUDA cores
```

若 `OPT_TPC_DEFECTIVE=0` 且全部 TPC 激活 → **无解锁空间**。

---

## 第 1 步：制作 USB 启动盘

```bash
# 在构建机（Linux/macOS/Windows）
rustup target add x86_64-unknown-uefi
cargo efi-tx  # 带 TX（写入）特性的 release 构建

# 生成 USB 根目录（Family 按你的 GPU 调整：40=Ada，30=Ampere，20=Turing，16=GTX 16）
./release/make-usbroot.sh -Family 40 \
  -AssetsExe ./target/release/assets.exe \
  -BootEfi ./target/x86_64-unknown-uefi/release/loader.efi

# 把 ./usbroot/ 拷入 FAT32 U 盘
```

---

## 第 2 步：从 USB 启动并运行 loader

1. 目标机从 USB 启动（UEFI 模式，Secure Boot **关**）
2. loader 自动执行——等待完成
3. **核对读回值**（不要只看 "FINISH"）：
   - `FEAT_PLM = 0xffffffff`
   - `SS0 = 0x88888888`
   - `SS1 = 0x8`
4. loader 链式交接 Windows/Linux 引导器

---

## 第 3 步：Linux 进系统后的解锁流程

### 3.1 准备环境

```bash
# 停用干扰服务
sudo systemctl disable --now nvidia-cdi-refresh.service
sudo systemctl disable --now nvidia-powerd.service 2>/dev/null || true
sudo systemctl disable --now nvidia-persistenced.service 2>/dev/null || true

# 停显示管理器
sudo systemctl stop display-manager  # 或 gdm3、sddm、lightdm

# 杀掉全部 GPU 进程
sudo fuser -k /dev/nvidia* 2>/dev/null || true
sudo fuser -k /dev/dri/card* 2>/dev/null || true
```

### 3.2 卸载 NVIDIA 模块

```bash
# 快照当前模块（用于恢复）
lsmod | grep -E '^nvidia' > /tmp/nvidia_modules_before.txt

# 按依赖逆序卸载
sudo modprobe -r nvidia_uvm nvidia_drm nvidia_modeset nvidia 2>/dev/null || true

# 确认已卸载
lsmod | grep nvidia  # 应为空
```

### 3.3 Secondary Bus Reset（SBR）——关键步骤

**FLR 无效**。只有 SBR 能触发完整的 GSP 复位。必须在 `nvidia` 模块已卸载时执行；AON 解锁状态能在复位后存活（`FEAT_PLM`/`SS0`/`SS1`/`RECONFIG_PLM` 保持打开，diag 仍报 `VERDICT: UNLOCKED`）。

```bash
# GPU 功能设备本身（BDF 按你的卡调整）
GPU_PCI="0000:01:00.0"

# 把端点的复位方式设为 bus（SBR）
echo bus | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset_method

# 通过端点自己的 reset 文件触发 SBR
echo 1 | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset

# 恢复原复位方式
echo default | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset_method

# 等设备回来
sleep 3
```

### 3.4 恢复 PCI CMD 寄存器

SBR + 模块卸载后 BAR0 读全 1。恢复 MEM+BME+I/O：

```bash
# 0x0007 = MEM（bit 1）+ BME（bit 2）+ I/O（bit 0）
sudo setpci -s 01:00.0 04.w=0007

# 验证
sudo setpci -s 01:00.0 04.w  # 应显示 0007
```

### 3.5 清除残留 OVR

```bash
# 先读全部 12 个 GPC_OVR 槽位（g=0..11；地址 = 0x820a40 + 4*g）
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --read-offset 0x820a40-0x820a6c

# 清掉每个读到非 0 的槽位（示例清 GPC0）
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --target-offset 0x820a40 --value 0
```

### 3.6 OVR Race + 驱动重载

```bash
# 带 WPR 同步与禁用 PM 跑 OVR race
sudo python3 tools/diag-unlock.py \
  --bdf 0000:01:00.0 \
  --ovr-race \
  --sync-wpr \
  --sync-timeout-ms 20000 \
  --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'
#（-C /dev/null 绕过 blacklist/alias-off 主机；modprobe 正常解析时可省略）
```

**预期输出**：race 成功，驱动加载，拓扑显示 22 SM。

### 3.7 验证解锁

```bash
# 多种验证手段
nvidia-smi --query-gpu=multiprocessor_count --format=csv,noheader
# 应输出：22

python3 -c "import torch; print(torch.cuda.get_device_properties(0).multi_processor_count)"
# 应输出：22

# 活体 TPC/SM 拓扑扫描（打印 VERDICT 行；当前
# --ovr-race 会在结束时自动做这套验证）
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --read-offset 0x820760-0x820780
```

---

## 第 4 步：跨重启持久化设置

### 4.1 禁用 RTD3 电源管理

```bash
# 创建 modprobe 规则
echo 'options nvidia NVreg_DynamicPowerManagement=0' | sudo tee /etc/modprobe.d/nvidia-pm.conf

# 更新 initramfs
sudo update-initramfs -u

# 开机强制 GPU 上电（systemd 服务）
sudo tee /etc/systemd/system/nvidia-power-on.service <<'EOF'
[Unit]
Description=Force NVIDIA GPU power on
After=multi-user.target

[Service]
Type=oneshot
ExecStart=/bin/bash -c 'echo on > /sys/bus/pci/devices/0000:01:00.0/power/control'
RemainAfterExit=yes

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl enable nvidia-power-on.service
```

### 4.2 恢复服务

```bash
sudo systemctl enable --now nvidia-cdi-refresh.service
sudo systemctl enable --now nvidia-persistenced.service 2>/dev/null || true
```

---

## 故障排查

| 症状 | 原因 | 处理 |
|------|------|------|
| dmesg 出现 `Xid 120` / `Xid 154` | RTD3 电源状态冲突 | 强制 `power/control=on` + `NVreg_DynamicPowerManagement=0` |
| "No transaction target" / 找不到 PCIe | loader 没枚举到 GPU | 检查 Secure Boot 关、CSM 关、UEFI 模式 |
| OVR race 超时 | 错过 WPR 窗口、残留 OVR | 清 `0x820a40`，确认 SBR 完成，加大 `--sync-timeout-ms` |
| 驱动加载后仍 20 SM | 没做 SBR 或用了 FLR | **必须 SBR**，不能用 FLR |
| `devmem` 报 "Operation not permitted" | `CONFIG_STRICT_DEVMEM=y` | 以 `iomem=relaxed` 内核参数启动 |
| `nvidia-cdi-refresh` 反复拉起模块 | 服务自动重启 | 解锁前 `systemctl disable --now nvidia-cdi-refresh.service` |

---

## 自动化

PR [#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556) 把一键自动化并进了 `--ovr-race` 本身：对活卡，它把本指南 3.1–3.7（服务/容器/占用者下线、模块卸载、SBR、PCI-CMD 修复、定时三明治、模块重载、验证）合为一条命令，失败或中断时沿 `finally` 路径恢复一切。`--dry-run` 先做只读计划校验：

```bash
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr --dry-run
```

> **注**：#555 原始本地补丁里的 `--ovr-auto` 已不作为独立标志存在；其行为就是 `--ovr-race` 的默认值。上面的手动步骤仍是理解工具底层行为的参考。

---

## 参考

- Issue [#555](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555) — 原始 AD107 报告
- Issue [#237](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237) — 驱动重载顺序
- PR [#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556) — `--ovr-race` 完整 Linux 事务
- [Linux OVR 热重载：机制与 #555 实测证据](linux-ovr-hot-reload.md) — 为什么是 SBR 而不是 FLR
- `docs/compatibility.md` — 兼容性矩阵
- `docs/community-reports.md` — 社区硬件实录
