# Stage B 放置臂（rebar_place/rebar_expand/rebar_place_at）OVMF 负控（v2.2.4-place.1，2026-12-16）

Issue #335 的 Stage B 实现（`loader/src/rebar_place.rs` +
`reswin::plan::plan_placement`）首次冒烟。QEMU q35 + 钉版 OVMF
（无 NVIDIA GPU）覆盖门控/ini 解析/无靶惰性路径；正向放置由
`reswin` 46 项单测 + `sim --test rebar_place` 7 场景
（#335 2G 尾洞放置、Z170-A 钉 ceiling 32G 扩窗、D#324 拒绝、
journal 逐步 containment 不变量）覆盖；真机首轮待 bench
（`rebar_place_at = 0x2000000000/0x1000000000` + `rebar = 15/9`）。

二进制：`cargo efi-tx`，banner `v2.2.4-place.1`，`loader.efi` sha256
`dd808d6676c2bf491e17c6c41d0127f6e79d87d3eeb5df29364ae9ea1a7644f0`。

## 判据与结果

| # | 判据 | 日志 | 结果 |
|---|---|---|---|
| 1 | tx.ini `rebar = 11/9` + `rebar_place` + `rebar_place_at = 0x2000000000/0x800000000`（无 NVIDIA GPU） | `serial-place1.log` | ✅ 全臂武装下零 `REBAR-PLACE` 行——`SAMPLE: no NVIDIA GPU present, skipped (negative control path)` → `TX: no transaction target ... chain-loading unchanged`。新臂对无靶 boot 完全惰性，链路径不变 |
| 2 | ini 坏值 `rebar_place_at = 2000000000/800000000`（十进制，无 0x） | `serial-place2.log` | ✅ `INI-REFUSED: \tx.ini line 5: rebar_place_at wants '<hexbase>/<hexlen>' ... hex parse failed` → `FINAL: \tx.ini refused - nothing was written to the GPU`。新键的解析/拒绝路径在真实二进制里端到端生效 |

## 说明

- 复用 `.qemu-acpi-patch/run.py` 头less 骨架（q35 + 钉版
  `sim/qemu/edk2-x86_64-code.fd` + VVFAT usbroot）。
- 冒烟盘每次运行后重写 `tx.ini`；`BOOTX64.EFI.bak` 是 acpi.6 轮旧档。
- 与 Stage A 负控（[platform-window-qemu-smoke](../platform-window-qemu-smoke/README.md)）
  同判据形状：无 NVIDIA 靶 = 零 `REBAR-PLACE`/零写。
