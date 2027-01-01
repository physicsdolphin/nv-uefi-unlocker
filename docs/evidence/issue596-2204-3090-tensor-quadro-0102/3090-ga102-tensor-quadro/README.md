# RTX 3090 24 GB GA102（10de:2204）张量 + Quadro 解锁开发者反馈包

状态：**提交就绪草稿，尚未提交 GitHub issue，也未上传附件。**  
模板：[02-hardware-report.yml](https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/.github/ISSUE_TEMPLATE/02-hardware-report.yml)（已按其中“摘要 + 八个字段”的格式撰写；EFI、系统内读回、性能分开）。  
状态范围：**张量 + Quadro 双解锁；核心保持 82/84 SM stock；当前系统已回到出厂 stock。**

## 提交入口

- **建议标题（报告文件 H1，直接用于 GitHub issue 标题）：**

  `[Report] RTX 3090 24 GB GA102 (10de:2204) + MSI MEG X570 GODLIKE — tensor + Quadro unlock, core stays 82/84 SM, Quadro OpenGL 28–33× (rc7)`

- **Issue 正文：** [01-tensor-quadro.md](01-tensor-quadro.md)。模板注释建议用 `gh issue create` / `--body-file`（或普通 issue）提交 Markdown：标题取报告 H1，正文从 `## 摘要 / Summary` 开始，避免 H1 与标题重复。若手工使用 YAML 表单，则按相同标题把各节分别填入对应字段；摘要可放在最前或随正文附上。
- **附件：** 本包 `attachments/` 下共 **105 个文件、4,211,659 B**；完整 ZIP 为反馈目录中的 `3090-ga102-tensor-quadro-feedback.zip`（与本包文件夹同级），其 SHA-256 见同名 `.sha256` 文件。`attachments/` 中的文件也可以单独上传。
- **标签：** 模板自带 `report`。不要自行维护 status、GPU-family 或 form-factor 标签；由维护者按证据判定。

![解锁/出厂性能比值总览](attachments/charts/05-overview-ratio.png)

## 主要结论

| 项目 | 出厂 stock | 张量 + Quadro 解锁 | 变化 |
|---|---:|---:|---:|
| 4096³ FP16 / BF16 / TF32 GEMM | 67.10 / 68.01 / 33.79 TFLOPS | 111.10 / 113.11 / 55.64 | **+65.57% / +66.31% / +64.66%** |
| 8192³ FP16 / BF16 / TF32 GEMM（两轮均值） | 66.89 / 68.595 / 36.525 TFLOPS | 106.14 / 109.57 / 60.64 | **+58.68% / +59.73% / +66.02%** |
| FurMark 六轮全均值 | 14,044.833 | 14,044.833 | 0.000% |
| 3DMark Time Spy Graphics | 18,935 | 18,928.5 | -0.034% |
| Quadro `GL_LINE_SMOOTH` | 44.34 FPS | 1380.08 FPS | **31.12×** |
| Quadro 双面光照 | 157.00 FPS | 4434.90 FPS | **28.25×** |
| Quadro CAD 组合 | 27.68 FPS | 913.66 FPS | **33.01×** |

共同条件：风扇 **100%**、功耗墙 **350 W**、驱动 **617.14**、核心 **82/84 SM stock**。FP32 strict、INT8、D2D 控制项基本不变；两个 Quadro 控制负载为 0.99× / 0.85×。完整方法、口径、边界与原始证据索引见报告正文。

## 三次 boot 与证据对应

| 会话 | Boot（+08:00） | 状态 / 用途 | 主要附件 |
|---|---|---|---|
| A：stock 通用基线 | 2027-01-02 00:23:42 | 通用/计算性能基线；未用 F | `ssdiag/stock-baseline-*.txt`、`gemm/stock/`、`furmark/stock/`、`3dmark/stock-summary.json`、`3dmark/raw/stock/` |
| B：张量 + Quadro 解锁 | 2027-01-02 01:01:34 | F 盘启动；EFI 日志、系统读回、通用性能、Quadro 解锁态 | `loader.log`、`ssdiag/unlocked-*.txt`、`quadro/unlocked/`、`gemm/unlocked/`、`furmark/unlocked/`、`3dmark/raw/unlocked/` |
| C：重启后 stock | 2027-01-02 01:34:05 | 未用 F；Quadro 出厂态 A/B；当前状态 | `inventory.txt`、`ssdiag/stock-quadro-*.txt`、`quadro/stock/` |

各组读回与性能测试属于同一 boot；A/B 的性能比较是**跨 boot 观测性对照**。报告没有把 2027-01-01 的 `quadro = false` 仅张量运行并入本次双解锁数据。

## 包结构

```text
3090-ga102-tensor-quadro/
├─ 01-tensor-quadro.md              # 可直接提交的 issue 正文（H1 为建议标题）
├─ README.md                         # 本说明
├─ manifest.json                     # 报告、附件大小 / SHA-256 / 类别 / boot 说明
├─ SHA256SUMS.txt                    # 逐文件校验清单（含 manifest.json）
└─ attachments/                      # 105 个原始/派生附件
   ├─ loader.log, tx.ini, nvuu-stick.json, build-ga102.log
   ├─ inventory.txt, gpuz.txt
   ├─ ssdiag/                        # 8 份完整 ssdiag（四阶段 pre/post）
   ├─ cuda-sm/                       # 8 份 CUDA SM 探针
   ├─ nvidia-smi/                    # 8 份 pre/post 状态 CSV
   ├─ gemm/                          # stock / unlocked 原始 GEMM 日志
   ├─ furmark/                       # stock / unlocked 各 6 轮 console + GPU CSV
   ├─ quadro/                        # A/B 原始运行、analysis、上游脚本与工具
   ├─ 3dmark/                        # 两状态摘要 + 4 个原始 .3dmark-result
   ├─ summary/                       # 风扇 100% 全部测试汇总 JSON / CSV
   ├─ charts/                        # 5 张 PNG 对比图
   └─ reports/                       # 4 份被复用的本地完整报告
```

`manifest.json` 为包内文件记录来源状态、用途、字节数和 SHA-256；`SHA256SUMS.txt` 可用于整包校验。ZIP 自身的哈希在 ZIP 旁的 `.zip.sha256` 中（ZIP 无法包含自身哈希）。

## 关键附件说明

- **EFI：** `loader.log` 714 行 / 75,586 B，SHA-256 `fbe6f4f67a0d876e1d75334eaf7a208504dd9d923c29734764715a8318dcced8`。含手动 Enter、payload 匹配、张量与 Quadro selector 结果、POST-FLR、POST-GOP（canary intact）、FINAL。完整原始日志，未折叠、未截断。
- **系统内：** 八个 `ssdiag` 覆盖解锁/出厂各阶段测试前与测试后，全部完整。解锁态 `UNLOCKED`、`0x823808=0x03900888`、`READOUT_0=0x300`、82/84 SM、`OVR` 全 0；出厂态 `NOT_UNLOCKED`、`READOUT_0=0x233`。
- **Quadro A/B：** `quadro/bench_opengl_quadro.py` 为上游未修改脚本，SHA-256 `84e16f594d8b72b5fc29da372c50fddad9125fac40317a513163297d7db59070`；每状态 5 个 `bench-run*.json`。`quadro/analysis.json` 中 `comparison.status=complete`。
- **性能：** `gemm/`、`furmark/`、`3dmark/`、`summary/` 提供原始与汇总数据；`charts/` 为派生图。所有报告数字均可在这些文件中追溯。
- **支持报告：** `reports/` 含 `fan100-all-tests-summary-rtx3090-20270102.md`、`tensor-quadro-unlock-rtx3090-20270102.md`、`quadro-capability-rtx3090-20270102.md`、`baseline-rtx3090-fan100.md`。仅张量 step 1 报告未包含在包内，报告正文已注明它不参与本次数据。

## 隐私与脱敏

`attachments/` 是**未改写、未脱敏**的原始证据：

- `loader.log`、`ssdiag`、`cuda-sm`、Quadro 脚本等含本机用户名 `Administrator`、机器名、`E:\Workspace\...` 路径、GPU 的 PCI 实例 ID 和部分软硬件标识。
- `inventory.txt` 含磁盘/分区 GUID、已安装软件和 PCI 设备列表；`build-ga102.log` 含本地 staging 路径。
- 报告正文没有写本机工作区绝对路径，只使用 `F:\...` 这一必要的启动卷路径和附件相对文件名。模板允许分享前脱敏；如要脱敏，请逐项替换并注意脱敏后文件不再与 `manifest.json` / `SHA256SUMS.txt` 中的原始哈希一致。

## 提交前检查与步骤

1. 阅读 [01-tensor-quadro.md](01-tensor-quadro.md)，确认“张量 + Quadro 双解锁、核心未解锁、风扇 100%/350 W、跨 boot”口径；不要改写成核心解锁或纯张量隔离。
2. 决定保留或脱敏附件。若保留原始包，直接用 ZIP 或上传 `attachments/` 中所需文件。
3. 按模板注释使用 `gh issue create --title ... --body-file ... --label report`，或在 GitHub 用该仓库的 **实测反馈 / Hardware report** 模板信息起草 issue；标题使用报告 H1，Markdown 正文粘贴 `## 摘要` 起的内容。若必须手工填 YAML 表单，则按相同字段标题逐段粘贴。**不要自动提交**；本包不会执行提交命令。
4. 上传附件。推荐至少上传 `3090-ga102-tensor-quadro-feedback.zip`；若希望维护者直接预览，另单独上传 `loader.log`、`ssdiag/`、`quadro/analysis.json` 和图表。本包不依赖自动上传。
5. 模板已带 `report` 标签；不要添加 status / GPU-family / form-factor 标签。不要编辑他人的 issue 或管理标签。
6. 核对包内哈希：

   ```powershell
   Get-FileHash .\3090-ga102-tensor-quadro-feedback.zip -Algorithm SHA256
   Get-Content .\3090-ga102-tensor-quadro-feedback.zip.sha256
   ```

**本包没有自动提交 GitHub issue、没有上传附件、没有修改上游仓库，也没有在本轮新增任何解锁或 GPU 写入；所有性能数据均来自 2027-01-02 已归档的风扇 100% 实测。**
