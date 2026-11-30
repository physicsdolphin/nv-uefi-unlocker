# 内屏亮度调节失效观测：native GOP 跳过后（2026-11-30，G614JV + 4060L）

## 观测事实（操作员实证）

- 载体：G614JV（MUX 独显直连，内屏 2560x1600 挂 AD107 dGPU）
- 触发：loader 事务 boot（native GOP 被跳过后）——loader 日志双证：
  `DETACH: GOP disconnect ... protocols 7 -> 4` 事务前断开；
  `CONSOLE: mirror re-enabled at handoff (detach path did not reconnect)`
  + `CHAIN: reconnect skipped on NVIDIA display` 交棒**不回连**（by design）
- 症状：**内屏亮度调节失效，卡在 100%**（滑条无效，屏常亮不可调暗）
- 对照案例：B 站联想机型同类失败**卡在 0%**（屏全黑）——同一失败类，
  卡死值不同 = 背光 PWM 极性/初值随 OEM 面板实现而异
- DDC-CI 实证：操作员以 DDC-CI 做了对照验证（记入本档作为控制通道
  差分项；内屏 eDP 背光的常规所有权在 ACPI _BCM/_BCL → GPU PWM 路径，
  DDC-CI 属外显协议通道，本条实证由操作员记录）

## 机制假设（未定谳）

背光 PWM 所有权移交缺口：MUX 直连下面板背光由 dGPU 驱动路径控制；
loader 按 TOTORONG 工艺刻意不回连 GOP（给 Windows 驱动干净的接管面），
但驱动的亮度初始化路径（ACPI _BCM → 驱动 PWM 寄存器）没有采纳固件
GOP 留下的背光态 → 停在断开瞬间的初值。0% / 100% 的差异 = 各 OEM
面板 PWM 初始极性不同。

## 影响评估

- 单次 boot 级、可复现（native 引导不跑 loader 即恢复）
- 屏可用（100% 亮度），非砖级；外显走 DDC-CI 的通路不受影响
- 与事务安全无关（FLR/unwind 正常）

## 车道登记（loader handoff craft）

TOTORONG 四难题之②（GOP 断连/重连）的笔记本 MUX 特化代价首次实测
归档。候选缓解（未立项）：
1. 交棒前 GOP 重连选项（tx.ini 臂）——代价是驱动接管面多一个 GOP
   客户端，需要对照 30/40 系桌面台的交棒判据重验；
2. 驱动侧 notes：交付文档注明 MUX 笔记本首 boot 亮度属已知观测。
关联证据：firstshot-six-witness-SUCCESS.log（同 boot 的 detach/chain
路径全记录）。
