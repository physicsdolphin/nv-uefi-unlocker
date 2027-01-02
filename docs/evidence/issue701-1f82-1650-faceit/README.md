# Issue #701 — GTX 1650 TU117 `10de:1f82`：Route B（MOK+shim+Secure Boot ON）14→16 SM；FACEIT TPM attestation 首个实机负例（2027-01-02）

来源：[Issue #701](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/701)（报告者 `fox1m`，2027-01-02T13:36:11Z 提交；labels `documentation`, `report`, `desktop`, `platform restrict`, `OS/Platform`, `TU11X`；归档时 0 条评论；正文中英双语）。附件：`loader-public.log`（71,128 B）、`shim-log.txt`（4,546 B，UTF-16LE）、`ssdiag-public.txt`（60,555 B），均原样归档。报告者自述日志已脱敏磁盘标识符（`[REDACTED-GUID]`）。

## 结论先行

- **卡与平台**：GTX 1650 4 GB，TU117 A1，`10de:1f82`（SUBSYS `1F8210DE`，VBIOS `90.17.4d.00.1e`）；i5-11400F / Gigabyte H510M K V2（BIOS `F5b`，06/11/2025）/ 16 GB / Windows 10 Pro 22H2 build 19045 / 驱动 537.58；UEFI、Secure Boot ON、TPM 2.0 ready、HVCI off、vulnerable-driver blocklist off。
- **配置**：官方 `v2.3.0-rc8`（`loader.log` built 2027-01-02 03:40:38 +08:00），`make-usbroot.ps1` 制盘，`-Family TU11x`；`tx.ini`：`tpc_unlock = all-off`、`chain_target = \EFI\Microsoft\Boot\bootmgfw.efi`、`chain_target_disk = 86e674ef-1c36-44d6-a752-6b654d05536c`。Secure Boot **Route B**：本地生成 MOK 证书，给 loader 补 `.sbat` 后用 MOK 私钥签成 `grubx64.efi`，配合 Ubuntu shim + MokManager 登记 `MOK.der`，U 盘 UEFI 启动。
- **EFI 结果（`loader-public.log`）**：TU117 die `0x167`（`PMC_BOOT_0=0x167000a1`），满 die 2 GPC × 4 TPC = 8 TPC / 16 SM。`TPC-EDIT: PLAN auto=all-off ... resolved_unlock=[0x1,0,0,0,0,0,0,0]`；`STATUS before=[0x31,0x30,0,...] after=[0x30,0x30,0,...]`，`active_tpcs=7->8 active_sms=14->16`；`TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16`；`TU11X-GEN3: SUCCESS`（四门 open）→ 干净 post-Gen3 FLR → `POST-FLR: verified` → `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok` → `HANDOFF-PCI` → `CHAIN-BOUNDARY: StartImage enter` 链回 `\EFI\Microsoft\Boot\bootmgfw.efi`。全链 609 行无错误中止。
- **FACEIT（本次报告的核心）**：Route B 解锁后 Windows 内 GPU-Z 报 1024 shaders（原 896）；但连接 FACEIT 账号时 FACEIT Anti-Cheat 报 **"Failed to validate boot device"**。同机从原厂 Windows Boot Manager 直启，FACEIT 通过，但 TPC 解锁丢失（回 896 shaders）。`Confirm-SecureBootUEFI = True`，TPM 2.0 ready。
- **性质判定：FACEIT 官方政策明确拒绝自签名 boot loader，不是 NVUU bug，也没有 loader 侧绕过空间。** FACEIT Support《[TPM attestation failed](https://support.faceit.com/hc/en-us/articles/20669555338268-TPM-attestation-failed)》（2025-06-18 发布、后续更新）Case 4 原文："Self-signed boot loaders are not allowed and will cause TPM attestation to fail. While standard boot loaders from major distributions (like Ubuntu or Fedora) are generally permitted, custom or self-signed versions will trigger this error." 官方给出的解法就是用主板启动菜单直进 **Windows Boot Manager**、绕过自定义 loader——对 NVUU 而言等价于放弃本次引导的事务（解锁丢失）。
- **二进制静态确证（辅助证据，2027-01-02）**：本项目从 FACEIT 官方 CDN 取得并解包了 FACEIT Anti-Cheat 安装包（`anticheat-client.faceit-cdn.net/FACEITInstaller_64.exe`，100,296,560 B，SHA-256 `47ca1e7232e74ef125cfe77bd82227f84ddaa69347747e81e5ddc6944d4ae8ba`，Authenticode 有效，签署者 `CN=ESL FACEIT Group Ltd.`，署名文件 `faceitservice.exe` v2.0.0.0 / `faceitclient.exe` v2.0.0.0）。`faceitservice.exe` 动态加载 `tbs.dll` 并解析 `Tbsi_Context_Create` / `Tbsi_GetDeviceInfo` / `Tbsip_Submit_Command` / `Tbsi_Get_TCG_Logs` / `Tbsi_Create_Windows_Key` 等；RTTI 含 `Attestation::getUnquotedPcrs` / `startAttestation` / `continueAttestation`；字符串与反汇编确认 PCR selection 读取、TPM 2.0 quote、TCG event log 收集与 Windows AIK 路径；`faceitclient.exe` 内含本地化错误文案 `TPM attestation failed.`、`TPM attestation is not ready.`、`Secure Boot attestation failed.`、`Secure Boot is not working properly.` 等。**PCR 的度量由固件/TPM 完成；FACEIT 服务读取 PCR、做 quote 并收集 TCG 日志，再作证明校验。** 本报告中的 `Failed to validate boot device` 字样未出现在当前客户端/服务的明文字符串里（应为服务端返回文案或错误码映射），但官方 Case 4 与其机制完全对应。
- **路线 A / B 均无法绕过**：Route B 的 `grubx64.efi` 是本地 MOK 自签的 NVUU loader（自定义/自签名 boot loader）→ 已有本次实机负例。Route A 只是把同一张自签证书追加进固件 `db`，loader 仍是自定义/自签 boot loader（且 `db` 改动还会改变 PCR[7] 侧的度量），按 FACEIT 同一政策预期同样被拒（未单独实测）。Route C / 固件 FFS 路线同为自定义/改固件（FFS 直接动 PCR[1]），更不能保证通过。面向 FACEIT + 当前 pre-driver 设计，二者互斥：FACEIT 侧只接受原厂/发行版官方签名链，走到原厂 WBM 就没有 NVUU 事务窗口。

## 证据内的矛盾（必须保留）

- **附件 `ssdiag-public.txt` 与正文引用不一致**：正文称 `ssdiag v0.9.16 --select 1F82` 报 `CANARY_A/B = 0x0164c0de/0x0165cafe -> intact`、`[PASS] TU11x Gen3 policy`、`[PASS] TPC reverse shadow: active_tpcs=8 active_sms=16`、`VERDICT [turing]: UNLOCKED`。但归档的附件实际内容为：`CANARY_A/B = 0x00000000/0x00000000 -> cleared`、`[FAIL] TU11x Gen3 policy: XP3G_OVR0=0x00000000 ...`、`[PASS] TPC reverse shadow: active_tpcs=7 active_sms=14`、`VERDICT [turing]: NOT_UNLOCKED (TU11x fuse-shadow checklist incomplete...)`、`CANARY: cleared + TU11x fuse-shadow state gone - a reset hit this boot after the EFI handoff`、`total: 7/8 TPC active = 14/16 SM`，且报告者自述 RTD3 为 suppressed。**该附件与"从原厂 Windows Boot Manager 直启（解锁丢失）后的系统状态"一致**，很可能是那一次引导的采样，而不是解锁轮的采样；正文引用的 UNLOCKED 输出来自另一轮（或未附原始文件）。**本目录原样保留附件，不替报告者改写。** EFI 侧 `loader-public.log` 自身证明事务成功（`TPC-EDIT RESULT OK`、`CANARY-SET readback ok`、`POST-FLR verified`、`HANDOFF`、`CHAIN-BOUNDARY: StartImage enter`），但系统内 `UNLOCKED` 轮的原始 `ssdiag` 输出目前缺附件；建议报告者补一份解锁轮（Route B 启动后、驱动加载前未做直启 WBM 对照）的完整 `ssdiag` 输出。
- 性能：BoosterX 1751→1886（+7.71%）与 CS2 "slight FPS improvement" 均为非受控观察，无时钟/温度/功耗记录，不能作为受控收益证据。
- 本轮只测了单机单配置（TU117 + H510M K V2 + Win10 22H2 + 驱动 537.58）；"同机原厂 WBM 通过 FACEIT"是唯一对照，未做 Route A 或 Route C 的 FACEIT 实测。

## 文件清单

| 文件 | 字节 | 说明 |
| --- | ---: | --- |
| `issue-701-body.md` | 4,313 | Issue 正文全文（原样） |
| `loader-public.log` | 71,128 | 报告者附的 Route B 完整 `loader.log`（原样，磁盘 GUID 已脱敏） |
| `shim-log.txt` | 4,546 | 报告者附的 `signtool verify` 输出（UTF-16LE，原样；显示 `BOOTX64.EFI` 为 Microsoft UEFI CA 2011 签名的 shim） |
| `ssdiag-public.txt` | 60,555 | 报告者附的 `ssdiag 0.9.16` 系统内输出（原样；见上方矛盾说明：附件为 `NOT_UNLOCKED` 状态） |
| `SHA256SUMS.txt` | — | 本目录文件 SHA-256 清单 |

## 关键日志摘录（`loader-public.log`）

- `TPC-EDIT: DIE TU117 ... 2 GPC x 4 TPC = 8 TPC / 16 SM full-die`
- `TPC-EDIT: STATUS before=[0x31,0x30,0x0,...] after=[0x30,0x30,0x0,...] active_tpcs=7->8 active_sms=14->16`
- `TPC-EDIT: RESULT OK - active TPC 7 -> 8, SM 14 -> 16 ... EN_SW_OVERRIDE=1 and required PLM gates stay open for OS`
- `TU11X-GEN3: SUCCESS - volatile PCIe Gen3 x16 capability active, four PLM gates open`
- `POST-FLR: verified (clean FLR + TU11X-GEN3 fuse shadows active, Gen3 capability present; four PLM gates kept open)`
- `CANARY-PRE: a=0x00000000 b=0x00000000 ctrl_pmc_boot_0=0x167000a1 (as found before any write)`
- `CANARY-SET: a=0x0164c0de b=0x0165cafe readback ok (armed after the last reset in the chain)`
- `CHAIN: pinned loader found ... \EFI\Microsoft\Boot\bootmgfw.efi` → `CHAIN-BOUNDARY: StartImage enter`

## 关联

- FAQ：[`#secureboot`](../../faq.md#secureboot) / [`#secureboot-vs-ffs`](../../faq.md#secureboot-vs-ffs)；English：[faq.en.md](../../faq.en.md#secureboot)
- 社区报告：[`docs/community-reports.md`](../../community-reports.md) / [`community-reports.en.md`](../../community-reports.en.md)
- FACEIT 官方：<https://support.faceit.com/hc/en-us/articles/20669555338268-TPM-attestation-failed>（Case 4 Self-Signed Boot Loaders）；<https://support.faceit.com/hc/en-us/articles/23117181142556-Windows-Security-Requirements-FAQ>
- 相关反作弊数据点：Vanguard 单点通过 `D#243`（MOK+shim，N=1）；腾讯 ACE 系仍未实测。
