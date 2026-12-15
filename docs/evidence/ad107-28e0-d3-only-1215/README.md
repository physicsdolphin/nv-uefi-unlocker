# G614JV（AD107 10de:28e0）D3-only 档现场报告：positive（解锁成功）

**2026-12-15，v2.2.3-acpi.8 单路径消融档。** 业主现场原话：

> 只patch D3是positive解锁成功

原文存档：[raw/owner-report-20261215.txt](raw/owner-report-20261215.txt)。

## 档位与结果

- 配置：`tx.ini acpi_patch = D3`（或 `\tx-acpi-patch.txt` 仅 `mode d3`）；
  loader 仅应用 rule-a/b D3/断轨靶，不生成 rule-c `GC6I` 编辑。
- G614JV 上 D3 档只命中并 no-op `RplSBTbt` 的 `PXP_._OFF`，`Opt2Tabl` 的
  `GC6I` 保持原厂实现（与 auto 双靶相对照）。
- 业主判读：**positive — 解锁成功**。

## 边界

本目录当前只归档业主现场判读原话；随附的 loader.log / 完整运行条件（是否
包含 S4 resume 段等）未在本轮提供，后续补到时再追加。
