# TU106 B''-stackpivot 单变量轮：六写 + 完整 `0xD27` 终端 → loader 全绿 + Windows GSP 接受（2026-12-03）

> 台架：TU106 2070 `1f07`，loader v2.2.0（built 2026-12-02 15:20:37 +08:00），
> `wpr = small`，tx.ini `i_know_what_i_am_doing = 2` / `output = normal`。
> 载荷 = `H:\v67-tu10x-four-plm.bin`（= `.tu-bench/v67-tu102-six-stackpivot-plm.bin`，
> sha256 `d662cc05…b9bd47e4`，fnv1a32 `0x9138a29d`）。
> 判读：**H2 定谳** —— 六写真写集本身无罪，缺的是 `0xD27` 的 PRI/service
> 释放；FF38 六写派发可保留，`six-stackpivot` 是 TU102 六写的第一个
> GSP 接受的生成模式。

## 1. 载荷身份（钉死）

| 项 | 值 |
|---|---|
| 载荷文件 | `\v67-tu10x-four-plm.bin`（64000 B；`v67-direct-ss.bin` absent，`ACCESS_DENIED` 后回退族默认） |
| fnv1a32（loader 行） | `0x9138a29d` |
| sha256 | `d662cc05926ae3133152a63bdd462053655361525894b6c0396dfb9fa9bd47e4` |
| 写集 | `0x409650=0xffffffff`、`0x409664=0x88888888`、`0x40966c=0x8`、`0x1fa828=0x0`、`0x1fa824=0x1ffffe00`、`0x1488=0xc0de0001` |
| 终端 | `0x5FF`→`0x64EC`（`mov $sp $r6`）→ CMP50 二次栈 `0xC100` → 第六写走 stock slot 文法 → `0x5FF`→`0xD27`（四笔 PRI 释放）→`0xCBD`→`0x1CDD`（mbox0=0）→`0x7C43` 阶梯 |

## 2. 单变量证明（机械比对）

`cmp -l .tu-bench/v67-tu102-six-stocktail-plm.bin .tu-bench/v67-tu102-six-stackpivot-plm.bin`：

- 相同前缀 **47876 字节**（`0x0000..0xBB03`，含 FF38 派发、写段/body、帧阵 1–4 全部字节）；
- 差异仅 **68 字节**，落在 `0xBB04..0xBBBD`（= DMEM `0xC104..0xC1BD`，二次栈/终端帧区）
  与 `0xF9B8..0xF9E9`（= DMEM `0xFFB8..0xFFE9`，末帧与终止符）——与 M3 失败轮
  （`3d64f892…`，stocktail 终端）构成严格单变量对：**派发与六写字节完全不变，只换终端**。

## 3. loader 侧读回（全绿）

| 证据 | 读回 |
|---|---|
| 六写 | `POST-BOOT: FEAT_PLM=0xffffffff SS0=0x88888888 SS1=0x8`；`WPR2_HI=0x0`；`WITNESS-TU10X 0x1488=0xc0de0001`（第六写；`0x1480/0x1484/0x148c=0` 是本载荷写集外的槽，0 = 未触碰，非缺写） |
| booter | `mbox live @sample 0: mbox0=0x31` → `@sample 2: mbox0=0x0` + `core halted`；`EXCI decode: EXPC=0x100 EXCAUSE=0x9 (INV_INS)`（成功轮的共同签名） |
| `0x35` | **未出现**（four-write 轮的 `0xCCB` held-slot 比较失败在本轮不存在——终端不经过 `0xCCB`） |
| WPR2 终态 | `POST-BOOT: SEC2 MAILBOX0=0x0 WPR2_HI=0x0`；`HANDOFF-OUT ... wpr2_lo=0x1ffffe00 wpr2_hi=0x0`（canonical cold shape；four-write 失败轮为 `HI=0x1ffee00 LO=0x1fec000`） |
| 收尾 | `TX: stock signature restored`；`FLR skipped`（Turing 语义）；`CANARY-SET ... readback ok`；`POST-GOP: unlock intact`；`HANDOFF-OUT ... tu10x:unlock=true`；chainload `BOOTMGFW.EFI` |
| Windows | **owner 报告：系统接受（无级联 TDR / 无洗回厂）** |

证据边界：`0xD27` 的四笔 service 写（`D200=0/D100=0x8E18/D200=0xC2/D100=0x8E08`）
本身没有事后读回记录（loader 不采样 SEC2 服务槽）；执行证据是链式推断：
①第六写落地（`0x1488=0xc0de0001`）证明二次栈 slot 文法重入成功——其尾部按构造
接 `0x5FF→0xD27`；②`mbox0=0` 证明 `0x1CDD` 发布器到达，而本构造中它位于
`0xD27` **之后**；③决定性外部证据 = Windows GSP 接受，而同一派发/同一六写字节
配 stocktail 终端（跳 `0xD27`）被拒收。

## 4. 结论

1. **H2 定谳**：`six-stackpivot`（FF38 派发 + 完整 pivot 终端）被 GSP 接受 ⇒
   六写 stocktail 的终端（缺 `0xD27` PRI 释放）是 M3 失败的唯一变量。
2. **`--gate six`（tu102）= 该六写 + pivot 终端嫁接版**（2026-12-03 起默认，
   无单独 flag——`six-stackpivot` 不入 CLI；`--gate six-stocktail` 已从 CLI
   退役（真写集 FIELD-RED），库内 replay probe 保留为历史对照）；旧 `0x6521` 级联退役（FIELD-FAILED）。
3. `0x1480/0x1484/0x148c=0` 不是缺写：本载荷写集只有单 marker（`0x1488`），
   三个槽属于 four-witness 实验载荷。
4. 4 写范式（`--gate four`）维持 FIELD-RED：它的 `0xCCB` selector-3 比较
   在硅上撞 held slot → `mbox0=0x35`；不能移植金标终端。

## 5. 文件

| 文件 | sha256 |
|---|---|
| `loader.log`（578 行，2026-12-03 取回） | `2b6c5128bcb71625e7a83db68807d6a5208ed202e45ed6c5035493e9ed6cd9fe` |
| 载荷 `.tu-bench/v67-tu102-six-stackpivot-plm.bin`（仓外） | `d662cc05926ae3133152a63bdd462053655361525894b6c0396dfb9fa9bd47e4` |
| 对照载荷 `.tu-bench/v67-tu102-six-stocktail-plm.bin`（仓外，M3 失败轮） | `3d64f89240eed77f632af2994453a8ae3c4647e3e9a44e93abf1ac08dd161c86` |
