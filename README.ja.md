# nv-uefi-unlocker: Gimpvidia の制限を元に戻す · [FAQ](docs/faq.en.md) · [ドキュメント](docs/README.en.md) · [Wiki](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)

## UPDATE: 2027-01-02 Pascal TPC コアのアンロックに成功 — GeForce 10 シリーズ実測; GP104 は GPC 単位の解放に対応; GP102 は TITAN XP 化に対応（GTX 1080 Ti 28→30 SM、実測）; 全 10 シリーズ/Pascal die を全量開放（MX150/GP108、P104-100、P100 を含む）、未検証 SKU は物理検証待ち（原理：https://aajax.top/2027/01/02/AGhostInTheFuseBox/）
## UPDATE: 2026/12/31 UTC+8 GTX 1650（TU106 ベースの `1f0a`）が完全な TU106 へアンロック: 14→36 SM（**CUDA コア +157%**）、7→18 TPC、3/3 GPC。Tensor/RT アレイは SM とともに復活し、Tensor パスは死んだ状態から生きた状態へ（HMMA 0.79→45.41/61.43 TFLOPS、Cyberpunk DLSS/RT ×1.39–3.54）——GTX が RTX になります！ ([#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449))
## UPDATE: 2026/12/29 UTC+8 TPC アンロック選手権が本日正式に開幕！（16/20/40 シリーズを全面サポート——シリコンくじで運試しを！）
## UPDATE: 2026/11/12 UTC+8 兄貴、どうやって Jensen の肩書きまで元に戻したんだ??!!
## UPDATE: 2026/11/24 UTC+8 どうやら Jensen に 0x88888888 と書き込むと辞任し、0x00000000 と書き込むと復職するらしい

[中文](README.md) | [English](README.en.md) | [Türkçe](README.tr.md) | [Русский](README.ru.md) | **日本語**

> **日本語ドキュメントについて:** このファイルはコミュニティによる日本語翻訳です。プロジェクトのコード、技術設計、リリースに関する決定はプロジェクト開発者に帰属します。最新の技術的正確性については、英語の本家ドキュメント、互換性マトリクス、FAQ ページを基準としてください。

**コアを去勢された GeForce は AI を半分の速度で動かしています——本ツールはドライバーが読み込まれる前にそれを修正します。**

## **["U SAY WHAT? — Gimpvidia の制限は元に戻せるのか???"](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)**

> 初めての方へ。[Wiki ナビゲーション](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki)から始めてください。インストールの入り口、モデル別 GPU 検索（[GPU-Lookup](https://github.com/physicsdolphin/nv-uefi-unlocker/wiki/GPU-Lookup)）、トラブルシューティング、用語集がすべてそこにあります。

[![version](https://img.shields.io/badge/version-2.3.0--rc8-brightgreen)](https://github.com/physicsdolphin/nv-uefi-unlocker/releases/tag/v2.3.0-rc8)
[![GeForce](https://img.shields.io/badge/GeForce-GTX%2016%20%7C%20RTX%2020%2F30%2F40-green)](docs/compatibility.en.md)
[![platform](https://img.shields.io/badge/platform-UEFI%20pre%20driver%20%7C%20Win%20%2F%20Linux%20%2F%20Hackintosh-blue)](docs/faq.en.md)
[![license](https://img.shields.io/badge/license-GPL--2.0-blue)](LICENSE)
[![stars](https://img.shields.io/github/stars/physicsdolphin/nv-uefi-unlocker?label=stars&color=yellow)](https://github.com/physicsdolphin/nv-uefi-unlocker/stargazers)

## エージェント支援によるデプロイ

[エージェント向けデプロイガイド](AGENTS.deploy.md)をあなたのエージェントに渡すか、以下のリクエストをそのままコピーしてください:

> https://github.com/physicsdolphin/nv-uefi-unlocker/blob/main/AGENTS.deploy.md に従って nv-uefi-unlocker をインストールし、私の GPU をアンロックできるようにセットアップして。

> **注意**: Claude や Codex などの一部の AI モデルは、安全上の理由から支援の一部を拒否することがある、というコミュニティからのフィードバックを確認しています。これは正常な挙動です。Antigravity、Kimi、GLM、DeepSeek、Qwen など審査の厳格さが低めのモデル、またはローカルにデプロイしたモデルの利用をおすすめします。

## GTX 16 + RTX 20 + RTX 30 + RTX 40 シリーズ向けの UEFI プリドライバー NVIDIA GPU アンロッカー ##

NVIDIA GPU の Tensor 演算性能をアンロックします。USB メモリから起動し、アンロックしてから、Windows、Linux、またはその他の任意のオペレーティングシステムへと続行します。VBIOS の書き換えは不要で、電源を切るとアンロックは解除されます。

**まず最初に → [FAQ](docs/faq.en.md)** を読んでください（USB ファイル配置 / 再ロックとスリープ / Thunderbolt と eGPU / Secure Boot / 安全性——運用に関するほとんどの疑問はそこに答えがあります。背景となる概念については [UEFI / DXE / チェーンロードとは何か](docs/faq.en.md#uefi-primer) を参照）

[プロジェクト予告動画を見る ↗](https://www.bilibili.com/video/BV1d6xN66ECM/)（簡体字中国語）
[公式動画: ツール概要 ↗](https://www.youtube.com/watch?v=y11Pluqoqhg) · [ノーカットの完全ウォークスルー ↗](https://www.youtube.com/watch?v=hrw1KBTM1EQ)

**実測で最大約 2.6× の FP16 / BF16 / TF32 Tensor スループット · FP8 は最大約 1.9× · 画像 / 動画生成 +14–75% · DirectML 推論カーネル最大 +94% · LLM 推論 prefill 最大 +19%（decode +5%）· VBIOS の書き換えなし、電源オフで解除**（ボード別のデータは[互換性マトリクス](docs/compatibility.en.md)を参照。ゲインは電力制限と精度パスに制約されます——LLM の行はデュアル GPU MoE のエンドツーエンド測定であり、マイクロベンチマークからの外挿ではありません）

[![アンロック能力表](docs/tools/unlock-capability.en.png)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock&lang=en)

*アンロック能力表 — [インタラクティブ版を開く](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?page=unlock&lang=en): issue / discussion のコアアンロック記録に加え、同型のワークステーションカードも含め、TPC 粒度で取り得る SM 数を列挙し（太字 = 観測済み）、出荷時 → 取り得る最大値をバーで表示します。*

[![理論上のアンロック後上限チャート](docs/tools/tflops-ceiling.en.svg)](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html)

*理論上のアンロック後上限チャート（FP16 · デスクトップ）— [インタラクティブ版を開く](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html): 5 つの精度タブ（FP32/TF32/FP16/BF16/FP8）、GTX 9 – RTX 50 のデスクトップ / ラップトップ / プロ / モバイルワークステーション / マイニング / データセンターの全ラインナップ、出荷時値の表示切り替え。[`?k=fp8`](https://physicsdolphin.github.io/nv-uefi-unlocker/tools/tflops-ceiling.html?k=fp8) で精度をディープリンクできます。これは理論上の物差しであり、上記の実測値とは異なります。[理論上の向上分析](docs/theoretical-uplift.en.md)を参照してください。*

## 互換性の概要

> アンロック互換性表: 各世代で何がアンロックでき、境界がどこにあるか（4 ファミリーすべてがラップトップとデスクトップをカバー）。カード別の証拠と制限事項は[完全な互換性マトリクス](docs/compatibility.en.md)にあります。

| シリーズ · ファミリー | 演算レート（SM / Tensor） | コアアンロック（SM / TPC / GPC） | Quadro ハードウェアグラフィックス | ReBAR / 大容量 BAR1 |
| --- | --- | --- | --- | --- |
| **GTX 16**<br>Turing TU116/TU117<br>（CMP 30HX 含む）<br>例外: TU106 GTX 1650<br>`1f0a` | ✅ `OPT_SM_SPEED_SELECT_*` の揮発的なヒューズシャドウクリア（リードバックで実証済み。スループットゲインの実測はベンチマーク待ち） | ✅ `tpc_unlock` が健全な `[OFF]` TPC を回復（GTX 1650 14→16 SM。1650 SUPER 20→24 SM）。GPC 全体の 2 パス `gpc_unlock` は候補。**TU106 ベースの GTX 1650 `1f0a` で成功: rc7 で GPC0 全体 + 全 TPC が復活し 14→36 SM（CUDA コア +157%）、Tensor/RT アレイが完全な TU106 とともに復元（GTX→RTX 能力）、[#449]** | ❌ 非対応（標準フローはスキップ） | ✅ ローダー XVE ペア（Turing ReBAR、`rebar = auto`） |
| **RTX 20**<br>Turing TU102/104/106<br>（CMP 40HX/50HX 含む） | ✅ FEAT `SS0/SS1`: FP16·FP32acc Tensor の半速が引き上げ（最大約 2×） | ✅ `tpc_unlock`（2080 Ti 34→36 TPC / 68→72 SM。2060 Mobile 30→34 SM）。✅ GPC 全体の 2 パス FLR `gpc_unlock`（RTX 2060 30→44 SM が初の実証。その他の TU102/TU106 はカード別候補、非 FLR カードは対象外） | ✅ デフォルトで ON（RTX 2070 OpenGL パス 26–36×） | ✅ ローダー XVE ペア、BAR1 最大 64 GiB |
| **RTX 30**<br>Ampere GA10x<br>（CMP 90HX 含む） | ✅ FEAT `SS0/SS1`: FP16/BF16/TF32 の半速が引き上げ（最大約 2×） | ❌ 現状は回復不可（DSOV が Row-0/1 の再センスをブロック。GA102 実験アームはシリコン上での成功がなく、実機リードバックは `ResenseBlocked`） | ✅ デフォルトで ON（3080 Ti FE 27.95× など） | ✅ ネイティブ ReBAR。ローダーがウィンドウを配置 / 拡張可能 |
| **RTX 40**<br>Ada AD10x | ✅ FEAT `SS0/SS1`: FP16/BF16/TF32/FP8 の半速が引き上げ（最大約 2×） | ⚠️ 単純な `[REC]` カットのみ: OS 内の `ssdiag --ovr-race` による 3 フェーズ OVR 復活（4050 20→24 SM、4080 76→80 SM、4090 128→130 SM など）。`tpc_unlock`/GPC 全体は非適用 | ✅ デフォルトで ON（30 シリーズと同じレジスタパス。Ada シリコンでの検証は保留中） | ✅ ネイティブ ReBAR。アンロックトランザクション後に逆順の XVE ペア（4090 48G はプラットフォームのウィンドウが許せば 64 GiB 層を試せる） |
| **Pascal**<br>GP102/GP104/GP106<br>GTX 10 シリーズ / Quadro / Tesla P<br>`--pascal-unlock` | ❌（Pascal には FEAT レートクランプなし） | ✅ **検証済み**：揮発的な Row 0/1 zero-sense + PMU DEVINIT リプレイで TPC をアンロック（GTX 1080 Ti 28→30 SM、GTX 1060 3GB 9→10 SM、GTX 1070 15→20 SM。8 枚の 10 シリーズサーバーで 30/30 を検証済み。全ラインナップ対応 — **2027-01-02 より device-ID allowlist を廃止し、Pascal die（GP100/102/104/106/107/108）の全 `10de` ID を開放（MX150/GP108、P104-100 1b87、P106、P100 を含む）。未検証 SKU の物理 zero-sense 検証は未実施。** 参考カードと境界は [Pascal ドキュメント](docs/pascal-gp106-unlock.md)） | ◐ 保留中（FECS Quadro オーバーライドには Linux での証拠あり） | ❌ ReBAR なし |
| **Volta / Maxwell 2**<br>GV100 / GM20x | ❌ | 🟡 **理論上**：BIP3/DEVINIT 構造は同系（Volta の読み取り専用スキャンは #649/#666 にアーカイブ済み。Maxwell 2 GM20x は `gm200_devinit_post` の PMU DEVINIT 経路を使用し、ヒューズマップは監査待ち）。TPC アンロックは実機待ち | ❌ | ❌ |
| Maxwell 1 / Kepler 以前<br>GA100 / Hopper / RTX 50 | ❌ | ❌ | ❌ | — |

**表の注記**

- **TU106 ベースの GTX 1650 `1f0a` に関する特記**: このカードは GTX 16 ブランドを冠していますが、RTX 20 シリーズの **TU106 ダイ**を使用しています。rc7 の `gpc_unlock=all-off` + `tpc_unlock=all-off` で GPC0 の行全体と追加の 5 つの TPC が復活し（14→36 SM、**CUDA コア +157%**、3/3 GPC、カット 0）、SM あたりの Tensor アレイと SM あたり 1 つの RT コアが SM とともに戻り、コンシューマー GTX カードとして初めて完全な Tensor/RT ハードウェア能力を得ます（出荷時の Tensor パスは事実上死んでいます: HMMA 0.79 TFLOPS、FP16 が FP32 より 3.3 倍遅い。アンロック後は HMMA 45–61 TFLOPS、Cyberpunk DLSS Transformer2 20.19→71.39 fps、RT Medium 11.87→32.41 fps）。このカードは依然として 4 GB / 90 W の `10de:1f0a` GTX 1650 として認識されます。この隠れたハードウェアを持つのは TU106 ベースの 1650 SKU だけで、TU116/TU117 は本当に RT/Tensor コアを欠いています（[#449](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/449)）。**ドライバースタックに関する注記**: この特定モデルのアンロックは、現状では GSP ドライバーモードを必要とするようです——レガシースタック（`EnableGpuFirmware=0`）では Windows が Code 43 を出します。これは、すべての Turing カードが GSP を必要とするという意味ではありません（TU106 ベンチ機である RTX 2070 でレガシー動作がシステム内で検証済み——後述の Turing ドライバースタックの注記を参照）。また Code 43 は、このカードがアンロックできないことを意味しません。

- **RTX 3050A Laptop `28e3` に関する特記**: このカードは RTX 30 ブランドを冠していますが、**Ada AD107 ダイ**を使用しています（14 SM / 1792 CUDA、フルダイは 24 SM。RTX 3050A は GA10x ではありません）。標準レート / Quadro / ReBAR パスは Ada `ad102` アセットファミリーを使用します。[#491](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/491) の読み取り専用 TPC スキャンでは、GPC0 のグループ全体が OPT/DEF/CP により無効化され（`OPT_GPC_DISABLE=OPT_GPC_DEFECTIVE=GPC_DISABLE_CP=1`）、加えて GPC1.TPC2 が DEF/CP、RECONF 0、ヒューズ/OFF 0、保護された DEF が 5 つ → **コアアンロックの候補なし**（Ada の `--ovr-race` は単純な `[REC]` のみをキャンセルするため適用外）。証拠: [issue491-3050a-28e3-ad107-readonly-1231](docs/evidence/issue491-3050a-28e3-ad107-readonly-1231/README.md)。

- すべてのアンロック状態は揮発的で、起動のたびにローダーが再生し、完全な電源オフで解除されます。`tpc_unlock`/`gpc_unlock` と ReBAR トポロジーの変更は S3 と非互換です（S3 レジュームはローダーをバイパスします）——S4 またはコールドブートを使用してください。
- 演算レート: 20/30/40 シリーズではアンロックが工場設定の半速 FP32 累算 Tensor パスを引き上げます。FP16（FP16acc）/ INT8 / INT16 / INT32 / FP32 / FP64 は工場出荷時から全速であり、アンロック対象ではありません。CMP マイニングカードは加えて全パスに ÷32 クランプを持ちます（32× 上限）。
- コアアンロックは健全な `[OFF]` TPC のみを回復し、工場設定の `[DEF]`/DISABLE_CP を保持します。`[DEF]` を強制するとドライバーがクラッシュしたり不正アドレスエラーが発生します（[Turing TPC アンロックマトリクス](docs/turing-tpc-unlock-matrix.md)を参照）。Ada OVR はドライバー有効化ウィンドウ内で OS 内の `ssdiag --ovr-race`（Linux では `diag-unlock.py --ovr-race`。手順は [FAQ](docs/faq.en.md#ovr-linux)）によって実行され、単純な `[REC]` カットのみをキャンセルします。`[OPT]`/`[DEF]`/GPC 全体の無効化は回復できません。
- 16 シリーズの標準フロー = 4 ゲート 64 KB ゴールデン + 揮発的ヒューズシャドウ Row-0/1 再センス + クリーンな Gen3 後 FLR（4 ゲートは OPEN のまま。Windows での受容は下流の cmp30hx-unlocker により実証済み）。加えて 3 つの Gen3 無効化シャドウをクリアし、XVE/XP Gen3 ポリシー/TLS を適用します。CMP 40HX の独立した Gen3 ステージはデフォルト OFF かつオフライン専用（+2 SM/TPC 拡張は保留）で、CMP 50HX の Gen2 は研究段階です。
- Quadro オーバーライドはデフォルトで ON（20/30/40 シリーズ。16 シリーズはスキップ）で、`GL_LINE_SMOOTH`、`GL_LIGHT_MODEL_TWO_SIDE`、CAD ワイヤーフレーム（約 26–39×）などの特定のハードウェアパスのみに影響し、一般的な演算には影響しません。`quadro = false` または `\tx-no-quadro.txt` で無効化できます。
- Pascal のアンロックはホスト OS 内の `ssdiag --pascal-unlock` / `diag-unlock.py --pascal-unlock` で実行されます（揮発的な Row 0/1 zero-sense + PMU DEVINIT リプレイ。EFI ローダー経路は使用しません。リセット/電源オフで工場出荷状態に戻ります）。2027-01-02 より device-ID allowlist を廃止し、全 Pascal die（10 シリーズ全 SKU、MX150/GP108、P104-100、P106、P100 など）を開放、非 Pascal die は拒否します。参考カードと境界は [Pascal ドキュメント](docs/pascal-gp106-unlock.md) にあります。`OPT_*_DEFECTIVE=0` は健康状態の証明ではありません。
- Volta（GV100）と Maxwell 2（GM20x）は理論上の対応です。BIP3/DEVINIT 構造は同じですが、まだ実機監査は行われていません。現在は読み取り専用スキャン / RAW `--fuse-window` のみ利用可能です。非対応ファミリー：Maxwell 1 / Kepler 以前 / GA100 / Hopper / RTX 50（Blackwell は起動チェーンに SEC2 セグメントがないため、キャリアが存在しません）。

## コミュニティの成功報告と再現

以下の**ハードウェア/モデルのグループ**から、ご自身のカード名を直接探して成功事例があるかを確認できます（PCI ID やチップのコードネームは事前にわからなくても構いません！）。ソースの一部は[動画のコメント欄](https://www.bilibili.com/video/BV1d6xN66ECM/)、一部は[コミュニティ検証アーカイブ](docs/community-reports.md)です。コメント欄の部分は視聴者からの報告です——関連する制限により GitHub にアクセスできない視聴者もいるため、私たちが彼らの結果を収集・共有する手助けをしました。あるモデルに複数の報告がある場合、最も情報量の多いものを採用しています。現行のサポートと既知の制限は、完全な[互換性マトリクス](docs/compatibility.en.md)を基準としてください。

この表は、前後（before/after）の測定、アンロック後のみのスクリーンショット、テキストのみの報告を区別しています。ベンチマークのゲインはアプリケーションのゲインではありません。オーバークロックや異なる電力設定を伴う報告にはその旨を記載しています。

| 報告されたハードウェア | コミュニティ報告 / 条件 | ソース |
| --- | --- | --- |
| RTX 2050 Laptop 4GB | EFI チェーン全通過、Windows 側 ssdiag が UNLOCKED を報告（PLM オープン、SS オーバーライド有効）。暫定的な PyTorch ピークは FP16 25.13 / BF16 25.33 TFLOPS、厳密なロック状態との A/B はまだなし | [#142](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/142) |
| RTX 3050 Laptop 6GB（MUXless） | GA107 ファミリーの OS 内 2 例目: v2.1.10 で全チェーンと Windows ssdiag `UNLOCKED`。同一マシン A/B で FP16 16.03 → 29.14（**+82%**）、BF16 +75%、TF32 +72%、両 FP32 コントロールはフラット。**ドライバー init は通過するが S3/S5 で解除**——ハイブリッドラップトップは起動ごとの再生を想定してください | [#188](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/188) |
| RTX 3050 Laptop 4GB（dGPU ダイレクト） | `25a2`（75 W 制限）の初の完全クローズ: 全チェーンに加え同一起動の ssdiag `UNLOCKED`/canary 無傷/両 D0。同一マシン A/B で TF32 1.76x（GHz あたり 2.03x）、BF16 1.77x、FP16 1.44–1.51x、FP32 コントロール 1.00x。新しいコンソール再バインドの NOT_FOUND 逸脱はアンロックに影響しません | [#236](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/236) |
| GTX 1650 / 1660 SUPER / CMP 30HX（TU117/TU116） | GTX 16 と CMP 30HX は標準の TU11x ルートを使用: 4 ゲート 64 KB ゴールデン + 揮発的ヒューズシャドウ Row-0/1 再センス + クリーンな Gen3 後 FLR（4 ゲートすべて OPEN のまま。ReBAR と 20 シリーズ標準の `tpc_unlock` が利用可能）。Windows での受容は下流の [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker) により実機実証済み。メインラインの `1f82` 配置実証と `21c4` EFI/OS 内記録は [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151)/[#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280) にあり、カード別の実機記録が蓄積中 | [#151](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/151) · [#280](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/280) |
| RTX 2060 12GB | 修正後に通過。6 回の単一変数ラウンドとオフライン PROM 解析により、ステージングを 4 GiB 境界のちょうど上に配置（性能数値なし） | [#89](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/89) |
| RTX 2060 Super 8GB | 全チェーン通過（[#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12)）。同一ダイの `1f06` 2 台目（Z390、617.42/GSP 615.78.05）は、OS 内 12 分間 + 高負荷 ComfyUI 拡散実行（1024²/30 ステップ）を通して `UNLOCKED` を維持し TDR 0: 55 s → 33 s/枚 ≈ **1.67x**（[#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99)） | [#12](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/12) · [#99](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/99) |
| RTX 2070 Laptop 8GB | v2.1.3 で通過。Turing ラップトップ初の成功で、そのクロスチップ署名が >4G アロケーション修正を駆動（性能数値なし） | [#16](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/16) |
| RTX 2070 8GB（開発者自身のテスト） | 全チェーン通過（FWSEC → BOOT_DIRECT booter → PLM オープン → SS0/SS1 リードバック）。FP32 累算 GEMM 36 → 60–63 TFLOPS（+67–75%）、当時は GSP モードが必要（small-WPR 下ではもう必須でない） | [最終結果](docs/evidence/m3-tu106/host-and-final-result.md) |
| RTX 2070 Super Max-Q（ラップトップ） | `1ed1` の初の OS 内: 同一スティックでの 2 ラウンド A/B——デフォルトの HIGH ステージングは常に 0x89 で終わり、`\tx-low-staging.txt` でグリーンになる。PyTorch FP16 26.63 → 35.15 TFLOPS（**+32%**）、FP32 コントロールはフラット。Linux プロプライエタリドライバー下で `UNLOCKED` | [#191](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/191) |
| RTX 2070 SUPER 8GB（デスクトップ） | `1e84`: ssdiag `UNLOCKED（オーバーライド値有効）` + Forge Neo Qwen-Image 1024² のエンドツーエンド実行（215 W 169.4 s / 219 W 134.8 s、非公式）。フォローアップ記録は PCIe x16 で FP16 56.06 TFLOPS（以前の x8 試行は帯域幅制限）。ロック状態との A/B なし | [D#174](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/174) · [D#197](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/197) |
| RTX 2080 8GB | v2.1.8 の修正後に通過。報告者は 8 回の単一変数ラウンドと動作マシンとのビット単位 diff で 0x91 を特定（性能数値なし） | [#62](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/62) |
| RTX 2080 Super 8GB | 0x91 修正後の再テストで通過: 46 → 68 TFLOPS（+47.8%）。その修正チェーンでの初成功 | [#14](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/14) |
| RTX 2080 Ti | 1 枚のカードでの厳密な A/B: FP16（FP32 累算）が 58.70 → 94.97 TFLOPS（+62%）を持続、FLOP/clk ×1.80、60 s ソークで 30,287 GEMM かつストール 0、TDR/WHEA なし。FP32/INT8/帯域幅は不変（300 W 制限、GSP ON） | [#125](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/125) |
| RTX 2080 Ti 22GB 工場改造（PEX88000 スイッチ） | v2.1.12-rc3、GSP モード、マーカー 0。スイッチ（Gen3 x8）の下流で EFI チェーンが完全グリーン、STAGING-FALLBACK 未発動、同一起動の ssdiag `UNLOCKED`（PLM オープン、canary 無傷、両 D0）。クロスブート A/B で FP16 56.11 → 86.27（**1.54x**、クロックあたり 2.07x）、全コントロールフラット、0.344 TF/W。rc3 Turing 初の実機実証。260 W 制限、S3/S4 未テスト | [#240](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/240) |
| RTX 3060 12GB | iGPU なしの H610M で v2.1.11。30 s のゼロ書き込みネガティブコントロール後、チェーンは完全グリーン（PLM 約 14.6 ms、POST-FLR を生存、canary 無傷、POST-GOP ゲート保持）。2 つの独立した出荷時ベースラインに対するレンジ形式 A/B: FP16 1.63–1.76x、BF16 1.80–1.94x、TF32 2.05–2.10x、両 FP32 コントロールフラット。**リードバック未検証**（昇格 ssdiag 待ち）。ディスクリプタ 113 個で、winload の 1024 プールを大きく下回る | [#238](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/238) |
| RTX 3060 Ti（Lenovo OEM デスクトップ） | 初の精度別ロック状態 A/B: FP16 30.25 → 56.41（1.86x、クロックあたり 1.96x）、BF16 1.84x、TF32 1.85x、FP32 SIMT コントロールは 0.95–1.01x でフラット。ロック状態は理論ピークの 46.7% に位置——クランプがちょうど半分であることの直接的な確認。また: v2.1.0 全チェーン（PLM フリップのリードバック、Inno3D Ice Dragon VBIOS をクロスフラッシュ） | [#199](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/199) · [#11](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/11) |
| RTX 3070 8GB（デスクトップ） | 初の `2488` 実機、公式 v2.1.11、OC なし。EFI チェーンが完全グリーン（claim ガードが競合を解決、POST-FLR を生存、canary 無傷、シャドウ ROM 再構築を検証）、完全な loader.log をアーカイブ。CLPeak FP16 43.3 → 88.1 / BF16 43.3 → 90.5 TFLOPS。OS 内リードバックなし | [D#234](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/234) |
| RTX 3070 16GB（Dell OEM 改造カード） | EFI チェーンが完全グリーンで、ログ上にすべてのリードバック（PLM フリップ、SS0/SS1、FLR を生存するセレクター、ネイティブ GOP 再構築）。同一マシン 4 精度 A/B: FP16 +79.9%、BF16 +78.8%、TF32 +81.2%、FP32 コントロール +3.9% でフラット。アンロック後の SM クロックは*より低い* = 発行レートの指紋。カード側の前提条件: **電源モードを「パフォーマンス優先」にする必要があり、さもないとブラックスクリーン**。OS 内リードバックなし | [#232](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/232) |
| RTX 3070 Ti（デスクトップ） | v2.1.10 全チェーンかつ **Windows で保持**（ssdiag リードバック: ゲートオープン、SS 有効）。同一スクリプト A/B: FP16 33.69 → 71.99（**2.14x**）、BF16 2.09x、TF32 2.20x、FP32/帯域幅コントロールフラット——工場クランプされた GA10x TF32 のデスクトップデータポイント | [#194](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/194) |
| RTX 3070 Laptop 8GB | FP16 42.05 → 82.06 TFLOPS。150W VBIOS とオーバークロック環境 | [S12](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318487921761&comment_secondary_id=318487921761) · [スクリーンショット](docs/community-success.md#s12) |
| RTX 3070 Ti Laptop | WMMA FP16 45.51 → 88.84 TFLOPS。cuBLAS FP16 はほぼ不変 | [S36](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322484248128&comment_secondary_id=322484248128) |
| RTX 3080 10GB | 初の `2206` ベアメタル Linux: 全チェーンに加え OS 内 diag `UNLOCKED` を ≥1.5 h 維持。同一セッションのゼロ書き込みネガティブコントロールと同一起動 A/B で 60.42 → 106.89 TFLOPS（**1.77x**、SM クロックあたり 2.05x、280 W で 99.67）、340 W。ssdiag リードバックなし、スリープ未テスト | [#230](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/230) |
| RTX 3080 12G LHR | FP32 累算リミッター除去の最もクリーンな同一形状 A/B（固定 SM 1740 MHz での 8192³）: FP16 累算 114.37 / FP32 累算 111.06 TFLOPS、比 0.971（リミッターが有効なら約 57）。936 FLOP/clk/SM = アーキテクチャの 1024 の 91%、出荷時 350 W の壁、OC なし | [D#227](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/227) |
| RTX 3080 20G | **Secure Boot オンでの初の完全クローズ**（shim + 自己署名 MOK、手動パッチの `.sbat`）: TF32 1.84–1.87x、FP16/BF16 1.65–1.74x、FP32 フラット、動画パイプラインはエンドツーエンドで -30.0% かつ**バイト単位で同一の出力**。BF16 GEMM 65 → 110–113（275 W 制限） | [#210](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/210) |
| RTX 3080 Laptop | 成功と約 33% 高い BF16 を報告。絶対的な前後値なし | [S18](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318503929089&comment_secondary_id=318523189905) |
| RTX 3080 Ti Laptop | v2.1.0 の成功報告。別の報告では BF16 45 → 72 TFLOPS、オーバークロックにも言及 | [S04](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322101380288&comment_secondary_id=322138152256) · [S09](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322187811968&comment_secondary_id=322187811968) |
| RTX 3080 Ti 20G（Tongde ネイティブ） | アンロック成功。デバイス ID/VBIOS は保留中（Tongde ネイティブは必ずしも ES ではない——修理カードや ES ベアダイの可能性。性能数値なし） | [コミュニティアーカイブ](docs/community-reports.md) |
| RTX 3080 Ti（デスクトップ、B850） | 同一シードの PNG ペア 3 組がバイト単位で同一: ComfyUI Krea 2 Turbo INT8 ウォームラン 43.31 → 38.87 s（**-10.3%**）、KSampler -15.0%。初の B850 プラットフォーム。アプリケーション層のみ——EFI ログ/リードバックなし、ツールバージョン未記録 | [#231](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/231) |
| RTX 3090 | ヘッドレス 4 GPU サーバー（ASUS C621E + 切り詰められた BMC）: トランザクション 4/4 グリーン（PLM 約 72 ms、SS 書き込み/読み取り、POST-FLR を生存、canary 無傷）。ハンドオフ後の bootmgr/grub ブラックスクリーンは GOP ハンドル順と結論づけられ、`673b8b9` で修正され rc3 でデフォルト ON、`\tx-gop-no-reorder.txt` が退避路 | [#228](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/228) |
| RTX 3090 20GB OEM（報告者ラベル） | FP16 77.36 → 115.20 TFLOPS。報告者はスリープ/レジューム後のアンロック喪失にも言及 | [S46](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322654906480&comment_secondary_id=322654906480) · [スクリーンショット](docs/community-success.md#s46) |
| RTX 3090 Ti | v2.1.10 マーカーフリー全チェーンに加え、**出力ハッシュ級の A/B**（SM 1440 → 1015 MHz で同一電力でより多くの仕事をこなす）: BF16 **1.66x**、273 W アンダーボルトで TF32 +58% / FP16 +44%、300 s 定常状態 +38%。HWiNFO はアンロック後に何も熱くなっていないことを示す。また: 同一 418.5W での H3 INT8 ワークフロー、合計 123.47 → 108.08 s/件 | [#195](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/195) · [S25](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322309028240&comment_secondary_id=322309028240) · [スクリーンショット](docs/community-success.md#s25) |
| RTX 4050 Laptop 6GB | 成功報告。アンロック後 FP16 39.15 TFLOPS のみ、オーバークロック設定あり | [S34](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322434523792&comment_secondary_id=322434523792) · [スクリーンショット](docs/community-success.md#s34) |
| RTX 4060 Laptop | v2.1.11、ハイブリッド出力、内蔵 ESP 型パーティション（USB スティックなし）: 全チェーンに加え ssdiag `UNLOCKED`/canary 無傷。A/B で TF32 +81%、FP16 +77–84%、BF16 +78–87%、FP8 58.63 → 103.24（**1.76x**）、FP32 コントロール -0.3% フラット。ランタイム再ロックは CUDA コンテキストのキープアライブ + ASPM オフで 12 分間 6/6 サンプル保持 | [D#229](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/229) |
| RTX 4060 Ti 8GB | 初の 8GB `2803` データポイント: リードバック通過（PLM オープン、SS0/SS1、READOUT_1=0）。cuBLAS 4096³ の中央値で FP16 45.59 → 77.36（+69.7%）、BF16 45.64 → 77.74（+70.3%）、TF32 20.06 → 41.91（+108.9%）、FP32 コントロールはノイズレベル | [PR #87](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/87) |
| RTX 4060 Ti 16GB | 2 名の報告者がアンロック成功と生成の高速化を記述、ASUS B550M を含む | [S05](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318384860033&comment_secondary_id=318425336033) · [S50](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318780355665&comment_secondary_id=318780355665) |
| RTX 4060 8GB（フォームファクター未指定） | MOSS Image、1024×1536、30 ステップ: 約 240 → 約 200 s | [S31](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318678373665&comment_secondary_id=318678373665) |
| RTX 4070 Laptop（`2860` · ASUS TUF F16） | FP16 N=4096: 33.296 → 64.005 TFLOPS。別の成功報告あり。`2860` の同一起動 EFI チェーン + ssdiag UNLOCKED（A/B なし） | [S21](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322273213728&comment_secondary_id=322273213728) · [S39](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322525434896&comment_secondary_id=322525434896) · [#202](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/202) · [スクリーンショット](docs/community-success.md#s21) |
| RTX 4070 デスクトップ | FP16 61.99 → 76.32–87.82 TFLOPS（150W/200W 条件）。生成 35 → 27 s | [S13](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322202417520&comment_secondary_id=322202417520) · [スクリーンショット](docs/community-success.md#s13) |
| RTX 4070（フォームファクター未指定） | Pony 1024²: 11.1 → 9.0 s。Wan2.2 5B / 49 フレーム: 96 → 78.2 s | [S44](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318864603793&comment_secondary_id=318864603793) |
| RTX 4070M 改造 | AD106 / 10de:2820。アップデート後に成功、FP16 40 → 70（単位未指定） | [S02](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322092618224&comment_secondary_id=322120397328) |
| RTX 4070 SUPER | ブリッジ BME 修正後、再生/アンロックが通過し、マーカー、SS0/SS1、POST-FLR 退出のリードバックが正しい。cuBLAS 8192 の 7 回にわたる中央値: FP16→FP32 累算 70.5 → 100.1、BF16 71.0 → 107.0、TF32 35.5 → 48.4、一方で FP16 累算と FP32 SIMT コントロールはフラットのまま（220 W） | [#3](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/3#issuecomment-6434240012) |
| RTX 4070 Ti（ASUS TUF OC） | ローカル改変 v2.1.9: リードバック全通過（POST-FLR 検証済み、HANDOFF-OUT すべて正しい）。cuBLAS 8192³: FP16 80.35 → 137.97（1.72×）、BF16 80.44 → 144.13（1.79×）、FP32 コントロール 1.01× | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| RTX 4070 Ti SUPER | OS 側 UNLOCKED スクリーンショットを含む。57.00 → 150.93 TFLOPS の報告はオーバークロックも変更 | [S07](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318434036593&comment_secondary_id=318434036593) · [S10](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322192703296&comment_secondary_id=322192703296) · [S23](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318588984337&comment_secondary_id=318588984337) · [S51](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318800216993&comment_secondary_id=318800216993) · [スクリーンショット](docs/community-success.md#s23) |
| RTX 4080 Laptop | FP16 約 57 → 約 80 TFLOPS を報告 | [S08](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318467714081&comment_secondary_id=318467714081) |
| RTX 4080 16GB | コールドブート一発成功: WPR2 → マーカー → PLM フリップ → 4 書き込み → セレクターリードバック → FLR 後に AON でセレクター生存 → bootmgfw ハンドオフ。2 つの独立した A/B で FP16 4096³ 100.53 → 185.50/185.24（1.85×）、BF16 4096³ 100.37 → 192.18/189.44（1.91×）、FP32 コントロール不変（340 W 制限） | [#53](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/53) · [Discussion #72](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/72) |
| RTX 4080 SUPER | 成功と約 1.85× を報告。アプリケーションのタイミングなし | [S24](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318597571313&comment_secondary_id=318597571313) |
| RTX 4080 SUPER 32GB 改造 | TRX40 上のデュアル GPU を含む。BF16 107.1 → 191.1、prefill +16.4%/+19.1%、decode +5.5%。また: SUBSYS `8986` 形態では FP16 1.81x / BF16 1.83x / TF32 1.58x（クロスブート比較）を示し、**HVCI オンでドライバー init を通してアンロックを保持** | [S11](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318394280177&comment_secondary_id=318482856705) · [S32](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318683830785&comment_secondary_id=318683830785) · [S43](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322585313104&comment_secondary_id=322585313104) · [#204](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/204) · [テスト条件が不完全な文脈](docs/community-success.md#s32) |
| RTX 4090 | スクリーンショット: TF32 79.4 → 148.5（単位未指定）。報告者は MOSS BF16 が約 15–20% 高速とも記述 | [S40](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322535665616&comment_secondary_id=322535665616) · [S45](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=322634742704&comment_secondary_id=322634742704) · [スクリーンショット](docs/community-success.md#s45) |
| RTX 4090 Laptop（`2757`、BIOS dGPU ダイレクト） | v2.1.5: 2 つの独立した成功（再起動とコールド電源オフ）、HANDOFF ブーリアンすべて正しいうえ ssdiag `UNLOCKED`、同一 OS からのロックベースラインをアーカイブ。同一スクリプト A/B で BF16 1.53x、TF32 1.47x、FP32 1.000x コントロール。v2.1.10/11 はこのマシンでロゴでハング（preload は現在デフォルトオフ）。issue はオープンのまま | [#198](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/198) |
| RTX 5060 Ti 16GB（ディスプレイ主カードとして） | Blackwell `2d04` はアセットファミリーマッピングがなく、デュアル GPU マシンで安全にスキップされ、システムは正常（副カードの 4060 Ti は全チェーン通過）。**5060 Ti 自体のアンロックではない**。[#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) 以降、ssdiag / diag-unlock / EFI SAMPLE がその FEAT ブロックとヒューズを記録（読み取り専用。ゲートは PL3 のみで、3 つの書き込みはすべて破棄される）——メカニズムと探索状況は [docs/blackwell-gb20x-status.md](docs/blackwell-gb20x-status.md) | [#56](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/56) · [#168](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/168) |
| GTX 1080 Ti（旧 EFI パスのネガティブコントロール） | 当時、3 台すべて EFI ローダーによって正しくスキップされました（Pascal は EFI トランザクションの対象外）。Pascal は現在 OS 内の `--pascal-unlock` で対応：GTX 1080 Ti 28→30 SM、8 枚の 10 シリーズサーバーで 30/30 検証済み — [証拠](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) を参照 | [#69](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/69) · [証拠](docs/evidence/gp102-1b06-30sm-ssdiag-0102/README.md) |
| Tesla V100-SXM2-16GB（ネガティブコントロール） | デュアル GPU マシンで `tx-select-bdf.txt` により除外。対象カードは正常にアンロック | [Discussion #140](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/140) |
| Quadro P600（ディスプレイ副） | iGPU なしの X99 マシンでディスプレイ副として使用され、ゼロ書き込みで正しくスキップ（ネガティブコントロール）。対象の 3060 12GB は正常にアンロック | [Discussion #131](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/131) |
| Quadro RTX 5000 | 報告者がフォローアップ予定として列挙、測定はまだなし | [S01](https://www.bilibili.com/video/BV1d6xN66ECM/?comment_on=1&comment_root_id=318379087793&comment_secondary_id=318379087793) |

### スクリーンショット例

例をクリックするとソースと条件が表示されます。[15 名の報告者による 22 枚の画像すべて、帰属と注記付き（中国語）](docs/community-success.md) · [ソースと SHA-256 インデックス](docs/evidence/bilibili-2026-11-02/sources.json)。

<table>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 3060 12GB</b><br>
<a href="docs/community-success.md#s30"><img src="docs/evidence/bilibili-2026-11-02/318661261937-1.png" width="420" alt="RTX 3060 12GB community report"></a><br>
<a href="docs/community-success.md#s30">原画像、ソースと条件</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 3080 10GB / UNLOCKED</b><br>
<a href="docs/community-success.md#s28"><img src="docs/evidence/bilibili-2026-11-02/322392362704-2.png" width="420" alt="RTX 3080 10GB / UNLOCKED community report"></a><br>
<a href="docs/community-success.md#s28">原画像、ソースと条件</a>
</td>
</tr>
<tr>
<td align="center" valign="top" width="50%">
<b>RTX 4060 Laptop</b><br>
<a href="docs/community-success.md#s16"><img src="docs/evidence/bilibili-2026-11-02/318513166865-1.png" width="420" alt="RTX 4060 Laptop community report"></a><br>
<a href="docs/community-success.md#s16">原画像、ソースと条件</a>
</td>
<td align="center" valign="top" width="50%">
<b>RTX 4070 Laptop</b><br>
<a href="docs/community-success.md#s21"><img src="docs/evidence/bilibili-2026-11-02/322273213728-1.png" width="420" alt="RTX 4070 Laptop community report"></a><br>
<a href="docs/community-success.md#s21">原画像、ソースと条件</a>
</td>
</tr>
</table>

## 実地事例

マトリクスを超えて、以下のクローズ済み事例は、このツールの背後にあるエンジニアリングの深さを示しています——それぞれ完全なログと証拠チェーン付きです:

- **改造 VBIOS による演算クラス P8 ロック（[#90](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/90)）**: 2080 Ti の EFI トランザクションは、booter をプレーンテキストに逆アセンブルすることで**ソースレベルで成功**していることが証明されました——Windows 側のブラックスクリーンと低クロックの真犯人は、カードにフラッシュされた kingpin クラスの極限テスト用 BIOS でした（NVIDIA が OEM OC ラボに提供する特殊 BIOS で、演算ワークロード向けの別個の P ステートポリシーを持つ）。指紋は、小売の壁を大きく超える `nvidia-smi` の電力読み取りでした。4 つの誤解を招く層（偽陰性の判定行、WHEA ハードウェアのミスリード、クリーンなストレステスト、シャント抵抗の疑い）が一つずつ剝がされ、最後の一撃は、その数値を認識した長年のカード改造の実地経験からでした。→ [5 層の完全なチェーン](docs/community-reports.en.md) · [メカニズムの未解決問題](docs/open-questions.md)
- **X99 + CSM ハンドオフの法則（[#35](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/35)/[#61](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/61)）**: 「トランザクションはグリーンだが Windows が Code 12 に着地」は、4 回の結論の反転を経て、ハンドオフのコンソール所有権の法則となりました——アンロック、チップファミリー、トポロジーとは独立で、CSM オフで修正されます。後に上流（Zagitta）のユーザーが X99 で独立に再現しました。→ [法則](docs/faq.en.md#recovery)
- **Thunderbolt のアンロック = 低ステージング（[#74](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/74)）**: TB プラットフォームでの ≥4 GiB DMA 到達不能の三死形状を、2 台のマシンと 2 つの実装での単一変数証明で特定し、これが 4 GB 未満のステージングを v2.1.8 のデフォルトにしました（以降反例ゼロ）。→ [フォレンジックマトリクス](docs/tu10x-booter-0x91-matrix.md)

精度別の理論上の向上（単純な分類。メカニズムの導出、世代別 SM 図、ストレッサーツールとの照合については[理論上の向上](docs/theoretical-uplift.en.md)を参照）:

| 精度 | 実行ユニット | 出荷時クランプ（RTX 20–40） | 上限 |
| --- | --- | --- | --- |
| FP16 · BF16 · TF32（FP32 累算 Tensor パス） | 第 2–4 世代 Tensor コア | 半速で出荷 | **2×** |
| FP8（E4M3/E5M2） | 第 4 世代 Tensor コア（SM89+） | 半速で出荷 | **2×** |
| FP16（FP16acc）/ INT8 / INT16 / INT32 / FP32 / FP64 | Tensor コア / CUDA コア / FP64 ユニット | なし（工場全速） | 1× |

実世界での倍率は、電力制限、メモリ帯域幅、ダイ別のビニングに制約されます（通常 1.5–2×、クロック正規化すると 2× に近づく）。CMP マイニングカードは例外です（全パスに ÷32 クランプ、32× 上限）。

[完全な互換性マトリクスと実地結果](docs/compatibility.en.md)（4090M 2757 / Alienware m18 R1 約 2x を含む） · [FAQ](docs/faq.en.md)

## はじめに

### 1. ツールを入手し前提条件を確認する

[Releases](https://github.com/physicsdolphin/nv-uefi-unlocker/releases) からパッケージをダウンロードして展開します。NVIDIA ファームウェアは同梱されていません。セットアップスクリプトが指定されたバージョンをダウンロードし、検証し、必要なファイルを生成します。

FAT32 の USB メモリを用意し、そのファイルをバックアップしてください。対象は UEFI モードで起動し、Secure Boot を無効にするか、自己署名 EFI 証明書が信頼されている必要があります（Secure Boot オンについては [FAQ の Secure Boot セクション](docs/faq.en.md#secureboot) を参照。`make-secureboot-cert` の A/B/AB 自動化を含む）。ラップトップでは、dGPU のみのディスプレイモードを優先し、ワンタイムブートメニューに入る前に OS で**再起動**を選択してください。

**Turing ユーザー（RTX 20 / GTX 16）へ:** v2.2.0 以降、デフォルトの small-WPR（960 KiB ヒープ）により、**GSP モードの従来のハード要件が撤廃**されました——TU106 ベンチ（2070 はディスプレイ出力カード）では、レガシースタック（`EnableGpuFirmware=0`、`GSP Firmware: N/A`）と GSP-ON の両方が、システム内でアンロックの最終状態を受け入れました（レガシー下では 3 つの終端——出荷時 / 6 書き込みピボットテール / 純ピボット——すべてが動作。GSP では 6 書き込み stocktail ではなくピボット終端を使用）。以前の「レガシー init TDR/Code 43」マトリクスはすべて big-WPR ジオメトリ（`tx.ini` の `wpr = big` が回帰コントロール）下で生成されたものでした。

GSP は依然として最も実地検証された推奨パスです。これを選ぶ場合、対象の Windows マシンで管理者権限の PowerShell から一度だけ以下を実行して再起動し、GSP ファームウェアが動作していることをスティック作成前に確認してください:

```powershell
.\enable-turing-unlock.ps1
```

レガシーユーザーはこのステップをスキップできます。Linux の Turing 対象も同様に、small-WPR 下では GSP-RM のハード前提条件がなくなりました（Cyridd の 40HX は Linux 610/615/620 で CPU-RM を実行。本プロジェクトのシステム内レガシー検証は TU106 Windows ベンチ上）。ハンドオフ後に電源喪失でアンロックが解除されるのを防ぐため、依然として [RTD3](docs/faq.en.md#linux) を確認してください。

### 2. 起動可能な USB メモリを準備する

展開したパッケージディレクトリから実行します。`-Family` を指定しない場合、スクリプトはこのマシンのカードを検出し、見つかったファミリーだけを正確にビルドします。別のホストでビルドする場合: 40 シリーズは `40`、30 シリーズは `30`、20 シリーズは `20`、16 シリーズは `16`（`tu11x`、CMP 30HX を含む）。**1 台のマシンに複数世代のカードがある場合は、カンマ区切りで列挙します**（`-Family 30,40` は無関係なアセットを引きずらずその 2 つだけをビルド。GTX 16 を含む混在では例えば `-Family 16,30,40`）。`-Family all` は 4 ファミリーすべて（`tu10x,tu11x,ga102,ad102`）を 1 本のスティックに入れます。スティックに入れなかった世代は起動時にスキップされ、`loader.log` に記録されます。メーカーは `BOOTX64.EFI` を、自身の隣と `EFI/BOOT/` サブディレクトリ下の両方で探します（リリース zip は後者のレイアウトで出荷、リポジトリのチェックアウトは前者。どちらも存在しない場合、エラーが両方の候補を示します）。

20 シリーズ TU10x ファミリーでは、メーカーはピン留めされたゴールデンのいずれかを選択できます: デフォルトの `-Tu10xPayload all-gates` / `--tu10x-payload all-gates`（12 書き込み: SS0/SS1、Gen3/TPC/PMGR PLM ゲート、WPR2。`tpc_unlock`/`tpc_lock` に必要）、または保守的な歴史的 2 書き込みゴールデンの `ss`（`FEAT_PLM`+`WPR2_HI`、ホストが SS0/SS1 を書き込み。追加ゲートなし。TPC ステージでアームされている場合、ローダーは GPU トランザクション前に拒否）。選択は `nvuu-stick.json` に `tu10x_payload` として記録されます。40 シリーズのメーカーパスにはこのオプションはなく、元の 4 書き込みペイロードを維持します。

30 シリーズ GA102 ファミリーでは、メーカーは 2 つのピン留めゴールデンを選択できます: デフォルトの `-Ga102Payload aon-all` / `--ga102-payload aon-all`（44 書き込み PLM-only 全 AON ゴールデン、SHA-256 `632b6828…`、FNV-1a32 `0x96010201`、`falcgen synth --family ga102 --gate aon-all` / `assets generate-ga102 --golden aon-all` で生成。#686 修正で旧 42 書き込み版のハードコードされた Quadro/SS0/SS1/witness を削除）: GA102 の AON 生存型 FEAT/XVE/XP3G/PTRIM/P2P/PMGR PLM ゲートのみ（44 ゲート。追加の FEAT tail 6 ゲート: 0x823b04 GFX_SPEED_SELECT、0x823b08 KFUSE、0x823b0c/0x823b10 GPC reshift、0x823b18 MEMQUAL、0x823b1c SECURITY_MONITOR。0x823b14 は stock-open のため省略）を開きます。SS0/SS1 と Quadro は FEAT ゲート開放後にローダーがホスト側で設定するため（`quadro = false` が有効）、オプトインの `ecc` / `rebar_cap` / `sriov` アームを利用できます。SR-IOV/ReBAR/ECC/row-remap の値は**書き込みません**——それらは使用前に PLM リードバックを伴う明示的な `tx.ini` アームのままです。歴史的な実地実証済み 1 書き込み `2a0aa1f8…` は `-Ga102Payload default` / `--ga102-payload default` で選択可能です。書き込みテールは PR #479 のクリーンアップを維持しています。選択は `nvuu-stick.json` に `ga102_payload` として記録されます。

Windows PowerShell:

```powershell
.\make-usbroot.ps1
```

Linux / WSL / Git Bash:

```bash
bash make-usbroot.sh
```

Windows は PowerShell 5+ が必要です。Linux バイナリは glibc ≥ 2.34 が必要です（例えば Ubuntu 22.04+ / Debian 12+）。初回生成にはインターネットアクセスが必要です。ダウンロードまたは検証の失敗を、別のファームウェアバージョンで代替せずに解決してください。

ファイルはローカルの `usbroot/` ディレクトリに生成され、そこには既に `EFI/BOOT/BOOTX64.EFI` とランタイムに必要なファイルのみが含まれます。`usbroot/` の**中身**をスティックのルートにコピーしてください（ディレクトリ自体を `U:\usbroot\` としてコピーしないでください）。

```text
USB メモリ（FAT32）
├── EFI/BOOT/BOOTX64.EFI
└── ファームウェアファイル（スクリプトが列挙する .bin ファイル）
```

生成された `v67-*.bin` アンロックファイルは保持してください。[ファイル一覧と用途の詳細](docs/faq.en.md#usb)。

**手動コピー不要のインストール（オプション）**: 生成後、スクリプトは既存の FAT32 パーティションを探し、ワンクリックでインストールするか尋ねます——内蔵ディスクの**非ブート**データ FAT32 パーティションは永続インストール先として提示され（その後はファームウェアのワンタイムブートメニューからのみそのボリュームを起動、スティック不要。ただしすべてのファームウェアが内蔵 FAT パーティションを列挙するわけではない——スティックは普遍的なパス）、USB メモリの FAT32 パーティションも同じコピー用に提示されます。外部の対象では、インストールはファイルを追加するだけです: 同一ファイルはスキップされ、同名で異なるファイルがあると一覧付きで対象全体を拒否します。インプレースアップグレード（古いファイルを上書きし、廃止された config/中間ファイルを削除）は、ルートの `nvuu-stick.json` が以前の nv-uefi-unlocker レイアウトを示している場合にのみ許可されます。パーティションが作成/リサイズ/再フォーマットされることは決してなく、システム ESP には一切触れず、NVRAM ブートエントリも書き込みません。

**内蔵永続インストールの注意点**: ファイルは内蔵ディスクに残るため、USB メモリを抜いても出荷時状態には戻りません——完了したらそのデータパーティションから本ツールのレイアウト（少なくとも `EFI/BOOT/BOOTX64.EFI` とルートのアセット）を削除してください。FAT32 パーティションは通常 OS から読み書き可能で整合性保護がないため、信頼できないユーザーやプログラムがそれを変更しないようにしてください。ファームウェア自体が内蔵 FAT ボリュームをブートエントリとして自動列挙または記憶することがあります（ツールは NVRAM を書きませんが、ファームウェアがそうするのは止められません）——初回起動後にファームウェアのブートメニュー/ブート順を確認して不要なエントリを削除し、ワンタイムブートメニューからのみ入り続けてください。システムボリュームを縮小したり自分でパーティションを作成したりする前には、データをバックアップし BitLocker 回復キーを確認してください（ツールはパーティションテーブルに一切触れません）。適格な対象がまったくない場合、スクリプトはどちらのルートを準備するかを表示します。スクリプト実行では `-NoInstallPrompt` / `--no-install-prompt`、または既存の対象には `-InstallTo D:\` / `--install-to <mountpoint>` を使用してください。

既存の `EFI/BOOT/BOOTX64.EFI` は置き換える前にバックアップしてください。システム ESP にコピーしたり、恒久的なブート順を変更したりしないでください。ファイルの詳細、別ホストでのビルド、GPU の選択、高度なオプションについては [USB ファイルとオプション](docs/faq.en.md#usb) を参照してください。

マシンやドライバーの状態が不明ですか？まず読み取り専用のプリフライトを実行してください: Windows では `ssdiag-x86_64-windows.exe --inventory`（別個のリリースアセット、管理者不要）、Linux では `python3 tools/diag-unlock.py --inventory`（root 不要）。ファミリーの受け入れ判定（IN-SCOPE/OUT-OF-SCOPE）に加え、既知の注意点（Secure Boot、Turing GSP モード、再ロックするドライバーファミリー）を表示します——そして issue 報告で求められるハードウェアブロックの、検索不要の情報源でもあります。

### 3. 起動して検証する

1. ファームウェアのワンタイムブートメニューで USB メモリを選択します。
2. バージョン画面で **Space または Enter** を押します。それ以外のキー、または 30 秒間入力がないとトランザクションが中止され、OS のブートローダーに戻ります。対象 GPU での一時的なブラックスクリーンやフレーム停止は想定内です。
3. 自動の OS ハンドオフを待ちます。ログはスティックルートの `loader.log` です。
4. Windows では、**独自のリリースアセット**として出荷される `ssdiag-x86_64-windows.exe` を実行して OS 内の状態を確認し（カーネルドライバーをラップする未署名ホストのため一部のエンジンがパッケージ全体をフラグするので、もう zip の中にはありません。[アンチウイルスの誤検知](docs/faq.en.md#av-fp) を参照）、同じワークロードで性能を比較します。Linux では、ソースチェックアウトから `sudo python3 tools/diag-unlock.py` を実行します。[検証と修復](docs/faq.en.md#ssdiag) を参照してください。コールドブートのたびに再生します。

スティックを選んでも点滅してブートメニュー（または直接 OS）に戻り `loader.log` がない場合、EFI は実行されておらず——何も書き込まれていません。たいてい `EFI/BOOT/BOOTX64.EFI` が欠けているか Secure Boot がまだオンです。[ノーブートチェック](docs/faq.en.md#no-boot) を順に確認してください。

STOP、障害、またはブラックスクリーンで固まった場合は、**同一セッションで再試行しないでください**。完全に電源を切り、スティックを取り外し、そのワンタイムエントリをスキップしてください（内蔵永続インストールの場合は出荷時 OS エントリを直接起動するか、先にそのデータパーティションから本ツールのレイアウトを削除）。[回復手順](docs/faq.en.md#recovery) に従ってください。

アンロックログはグリーンなのに Windows が起動しない（`0xc000009a` の回復画面）？メカニズムと現在のデフォルト修正は [ハンドオフ時の低メモリ](docs/handoff-lowmem.en.md) にあります。

段階的に（「読み取り専用 → 攪拌のみ → 実トランザクション」）検証またはデプロイしたいですか？[段階的トランザクションワークフロー](docs/staged-tx-workflow.en.md) を参照してください（コミュニティの実践。常駐内蔵パーティション形態は公式な推奨ではありません）。

EFI トランザクションはグリーンなのに OS が上がるとアンロックされていない？**issue を開く前に [アンロックされたカードが OS に到達すると再びロックされる理由](docs/faq.en.md#relock) を読んでください**——ほとんどの場合、ドライバーが対抗しているのではなく、プラットフォーム側のリセットや電源喪失イベントです。そのセクションにトリアージ、どのログ行をコピーするか、そして何が依然として役立つかがあります。

## ソースからビルドする（オプション）

リリースパッケージを使う場合はこのセクションをスキップしてください。Rust をインストールし、Windows では MSVC ツールチェーンを選択します。リポジトリのルートから:

```text
rustup target add x86_64-unknown-uefi
cargo build --release
cargo efi-tx
```

EFI プログラムは `target/x86_64-unknown-uefi/release/loader.efi` に生成されます。以下のコマンドでブートファイルを準備します（40 シリーズの例。30 シリーズは `-Family 30`、20 シリーズは `-Family 20`、GTX 16 シリーズは `-Family 16` を使用）:

```powershell
.\release\make-usbroot.ps1 -Family 40 -AssetsExe .\target\release\assets.exe -BootEfi .\target\x86_64-unknown-uefi\release\loader.efi
```

```bash
bash release/make-usbroot.sh --family 40 \
  --assets ./target/release/assets \
  --boot-efi ./target/x86_64-unknown-uefi/release/loader.efi
```
**ここで `-AssetsExe`/`-BootEfi`（または `--assets`/`--boot-efi`）が必須な理由**: これらがないと、メーカーは **`release/` 内の同梱コピー**にフォールバックします。これらはリリースパッケージングがリフレッシュされたときにしか変わりません。自前ビルドのチェックアウトでフラグを省略すると、より**古い** assets ツールと EFI が実行されることがあります——メーカーは現在この陳腐化を検出します（正しいフラグを示す黄色の `[stale]` 警告）。その警告に従ってください。

その後、上記のレイアウトで USB メモリにコピーします。[読み取り専用診断、テスト、開発ノート](docs/faq.en.md#layout)。

## falcgen: 第一原理のペイロードジェネレーター（開発ツール）

> **これは完全自動の攻撃面ジェネレーターです: 書き込みチェーンを入れると、ペイロードが出てきます。** 任意の `addr=value` のペアを 1 行与えると、起動可能な 64000 バイトのペイロードを出力します——フレーム文法、ガジェットアドレス、canary 規律、ダイ別フレーム予算はすべてジェネレーターが解決し、人間はポリシーを書くだけです。
> **PL0–3 のいずれかの特権レベルで書き込み可能な任意の対象が理論上生成可能です**——PLM ゲートがホスト書き込みをどの層でブロックしていても関係ありません: 書き込みパスは署名済みファームウェア自身が heavy-secure の中からヒューズウィンドウを通して書き込むものであり——PLM 不感かつ任意アドレス着地です（GA106 ベンチで 8 つのアドレスクラスが着地実証済み: 0x1480/0x1fa824/28/0x8203f0/0x820040/0x8200fc）。
> **1 回の起動で多数の対象を攻撃**: ペイロードあたり 20 シリーズで最大 **328 書き込み**、30 シリーズで **59**、40 シリーズで **6**、加えてドアが開いたらホスト側の追随書き込みは無制限——1 ショット = チェーン全体、起動ループのサイクルは不要です。
> 4 ファミリー × 3 モードのマトリクスはセルごとに実行され、セル別の FIELD ラベルが付きます: [falcgen-manual §4.5](docs/falcgen-manual.md) を参照——宣言の背後のすべてのセルがシリコンの証拠か正直なラベルを持ちます。

[tools/falcgen](tools/falcgen/README.en.md) は、このリポジトリのアンロックペイロード向け
研究/生成ツールチェーンです: 位置独立の fuc5 デコーダー + 狭いインタープリター
+ ガジェットスキャナー + ペイロードシンセサイザー——復号済みの booter
プレーンテキストだけを消費し、スタックジオメトリを自動的に導出し、
バイト単位で検証可能な V67 ペイロードを合成します（書き込みチェーンがペイロードの
唯一のポリシー入力です）。3 つのゴールデンテーブル（TU102/GA102/AD102）は
バイト単位で再現されます。GTX 16 シリーズ（TU116）は、上流テーブルなしで
完全に第一原理から生成された初のダイです。ファミリー別の SS アンロック
チェーンと AD102 BAR1（2^n サイズテーブル）はゲートプリセットとして出荷されます
（出力はピン留めされた SHA にバイト単位でピン留め）。ダイ別の書き込み予算
（TU102/TU11x=2、GA102=1、AD102=4）は機械的な境界であり——予算超過の
チェーンは拒否されます。

**完全オフライン、GPU 接触ゼロ**: synth は NVIDIA アセットを必要とせず、ペイロード
とゴールデンは git に入りません。通常のアンロックユーザーはこのツールを必要としません——
ハードウェア実行は常に別個にゲートされた決定です。詳しくは:
[falcgen README](tools/falcgen/README.en.md) ·
[マニュアル](docs/falcgen-manual.md) ·
[ゲートインベントリとスマッシング境界の台帳](docs/gate-inventory.md)。

## pe-sbat: Secure Boot ルート B 向けネイティブ `.sbat` パッチャー（開発ツール）

[tools/pe-sbat](tools/pe-sbat/README.en.md) は、shim ≥ 15.3 が要求する `.sbat`
セクションを追加し、結果を意味論的またはバイト単位で検証し、ハッシュ登録で
使われる shim/MokManager の PE イメージハッシュを表示する、依存関係ゼロの
ホストツールです。`make-secureboot-cert.ps1` は自動検出された `pe-sbat.exe`
を優先します（WSL `objcopy` はフォールバックのみ）。bash スクリプトは
`--pe-sbat PATH` を取ります。署名、鍵/MOK/shim/USB/NVRAM への操作、GPU/
ファームウェアへのアクセスは行いません。署名は `signtool`/`sbsign` に残ります。
ビルド: `cargo build --release --manifest-path tools/pe-sbat/Cargo.toml`。
[憲章と実装記録](docs/development/native-pe-sbat-tool.md) を参照してください。

## nvoc と組み合わせる

このツールは Tensor 演算性能をアンロックします。[nvoc](https://github.com/Skyworks-Neo/nvoc) は OS 内の電力、電圧、オーバークロック制御を提供し、両者は組み合わせ可能です。

1. このツールでアンロックし、OS 内の状態を検証してベースラインを記録します。
2. お使いの GPU がサポートする制御について [nvoc のドキュメント](https://github.com/Skyworks-Neo/nvoc#readme) に従います。kmd の電力壁アンロックはモバイル GPU で動作します。10/20 シリーズのデスクトップカードでの性能効果は未検証です。`set-volt-rail-limit` の電圧壁制御は 10 シリーズ以降の GPU に適用されます。
3. [cli-stressor-cuda-rs](https://github.com/Skyworks-Neo/nvoc/tree/main/cli-stressor-cuda-rs) で同じワークロードを比較し、電力、ホットスポット、スロットル理由を監視します。

組み合わせ動作は出荷時の電力・熱エンベロープを大幅に超えることがあります。冷却と電源供給の余裕を確認してください。[組み合わせテストの結果とリスク](docs/faq.en.md#nvoc-results)。

## 著者とチームについて

著者は長年のハードウェアオーバークロックと GPU 改造の愛好家で、
数百台の NVIDIA カード（マイニングカードや改造カードを含む）を
オーバークロック、改造、修理、運用してきました。ラップトップ、
デスクトップ、サーバーの運用、ハードウェア修理、UEFI BIOS 改造、
ハードウェアデバッグにわたる長年の経験があります。

このプロジェクトは、著者の同級生たちと行う学生主導の趣味の研究活動です。
したがって、ツール内のすべての書き込みパスは「リードバック検証 + 証拠の
アーカイブ」の規律の上に構築されています。障害シナリオの回復手順は
[安全上の制約](docs/faq.en.md#safety) に記載されています。

開発中に AI コーディングアシスタントが使用されました。このリポジトリの
すべてのコードと同様に、それらが生成したものはデフォルトでは信頼されません:
トランザクションコアは上流の GPL-2.0 実装の動作レベルの移植であり、
ハードウェアに触れる前に動作シミュレーターを通過しなければならず、
すべてのリリースの主張は実機リードバックに裏付けられています——
人間が書いたコードと AI が書いたコードに同じルールが適用されます。

## 参考文献とリポジトリ

このプロジェクトはコミュニティの成果の直接の受益者であり派生物です。
完全なクレジットは [docs/credits.md](docs/credits.md) にあります（各項目の
リポジトリ履歴における実際の役割と照合済み）。

**特別な感謝 — GTX 16 / CMP 30HX Windows 受容パス**:

- **[cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)（rommel193911）**:
  TU116 / CMP 30HX の Windows 受容パスを再現可能な実証に変えた初の公開プロジェクト——64,000 バイトの 4 ゲート V67 ゴールデン（`56e5addb…`: `DEBUGCTRL_PLM` / `FLOORSWEEP_PLM` / `XVE_B_PLM` / `XP3G_PLM0`、`$r3` エントリ + 書き込み専用 D27 終端）、ホストの揮発的ヒューズシャドウ Row-0/1 再センス（3 つの Gen3 無効化と 7 つの `SM_SPEED_SELECT` シャドウをクリア）、XVE/XP Gen3 ポリシーと GPU/上流ポート TLS シーディング、出荷時署名の復元、クリーンな Gen3 後 FLR シーケンス。本プロジェクトはそのルートを 20 シリーズ標準でメインラインに取り込みました（動作レベルの独立 Rust 実装、GPL-2.0-only。4 つの PLM ゲートはすべて本プロジェクトのデフォルトに従って OPEN のままで、クリーンな FLR が受容の判定基準）。そのコードやアセットをコピーすることなく行いました。その上流の方法論は **[Cyridd/cmpunlocker](https://github.com/Cyridd/cmpunlocker)** に由来します。それが推奨するドライバーパッチャーは **[dartraiden/NVIDIA-patcher](https://github.com/dartraiden/NVIDIA-patcher)** です（本プロジェクトのフローはそのパッチャーを必要としません——エコシステムの文脈としてクレジット）。[credits.md](docs/credits.md) の 16 シリーズセクションを参照してください。

**3 つの貢献には独立した行を割きます**（完全なリストは [credits.md §6](docs/credits.md)）:

- **[8bit2qubit](https://github.com/8bit2qubit)（PR #5）**: booter `0x89` の真の根本原因を診断し——GPU の上流 PCI ブリッジで Bus Master が無効だったため、デバイス DMA が Master Abort を受けていた——その修正（`BridgeMaster`: トランザクション前に有効化し、退出時に復元）と 4 枚目の検証カードを提供しました。デスクトップ全体の障害パターンはそこでクローズし、そのガードは今日に至るまですべてのトランザクションの必須前提条件です。issue #98 の記録正誤も彼らのものです: 各リリースタグでソースを確認し、同じマシンで 2 つのビルドを再実行して、欠陥を元の実装ではなく `4b7e955` に特定しました。[ブリッジ BME 根本原因記録](docs/bridge-bme-root-cause.md) を参照してください。
- **[seti9585](https://github.com/seti9585)（#107）**: v2.1.10 以降デフォルトのディスプレイ回復パスであるネイティブ GOP コンソール再構築（カード自身の未改造の出荷時 GOP をシャドウされた Option ROM から抽出し、明示的に起動する）は彼らの提案でした——彼ら自身の [RTX4080SUPER-Tensor-Core-Unlocker](https://github.com/seti9585/RTX4080SUPER-Tensor-Core-Unlocker) がそのメカニズムを先に実証し、我々の初期実装のソースレビューで `EFI_DECOMPRESS` プロトコル構造体の誤配置フィールド（#128 フリーズの根本原因、`edecba5`）を発見しました。リリースノートでもクレジットされています。実装は動作を借用した独立実装です（彼らのリポジトリにはライセンスヘッダーがありません）。
- **[cmpunlocker](https://github.com/Cyridd/cmpunlocker)（Cyridd）**: Turing の no-GSP（CPU-RM）パスの初のデュアル OS・再現可能な実証——40HX では 960 KiB（Windows）/ 1 MiB（Linux）のヒープが WPR の開始をネイティブ ACR 着地ゾーンの外に動かします。このリポジトリの 2026-11-30 の small-WPR デフォルトはそのジオメトリを前提とし（TU106 attempt8 がシステム内でレガシーを受容）、`wpr = big` が明示的なフォールバックです。ギャップ分析とジオメトリ比較: [docs/turing-cpu-rm-gsp-off-2026-11-30.md](docs/turing-cpu-rm-gsp-off-2026-11-30.md)。リポジトリは、彼らの代替 CYA/CFG ReBAR 有効化ルートをバックアップ（`rebar_route = cya_cfg`）として参照し、ReBAR ステージ B では、ACPI `_CRS` の傍らで配置空間を探るもう一つの方法として彼らの DXE GCD フリー MMIO アロケーション探索を参考にし、TPC アンロックでは、彼らのヒューズ行再センス方法論に従い、それをこのリポジトリの `falcgen` 生成の 12 書き込みピボット/全ゲートペイロードと組み合わせて、攻撃予算を最適化し、アンロックフローを安定させ、TPC/GPC の `[DEF]`/`[OFF]` マスキングメカニズムを特定し、TU10X GPU ファミリー全体でそれを検証・拡張しています。

開発中に実際に研究・引用したリポジトリは、
役割別にグループ化され、ローカルの追跡対象外 `reference/` ディレクトリに
クローンされています:

**トランザクションチェーンのソースと一次情報**

- [gpu-unlock](https://github.com/Zagitta/gpu-unlock)（GPL-2.0）——
  トランザクションチェーンの移植ソース。`unlock_610.c` をセクション
  ごとに読み込み、このリポジトリの mock テストの設計図
- [gpu-unlock-ada](https://github.com/JustAResearcher/gpu-unlock-ada)
  （GPL-2.0）—— AD10x 4 書き込みチェーンの起源。28e1 報告
  （Windroid234）は本プロジェクトの直接の基礎であり、ここでの 3 つの
  判定修正を駆動しました（FBPA `0xffffff0f` の受容、非致命的スクラバー、
  FLR なしの EALREADY）
- [gpu-unlock-bar1](https://github.com/84634E1A607A/gpu-unlock-4090-48g-64g-bar1) ——
  AD10x 大容量 BAR1 の参照ライン（メインラインには未マージ）
- [cmp90hx-unlock](https://github.com/WildFlash1st/cmp90hx-unlock) ——
  V67 ペイロードチェーンの起源
- [open-gpu-kernel-modules](https://github.com/NVIDIA/open-gpu-kernel-modules)
  （MIT）—— 起動パスの一次情報: Turing の 4 つの世代差
  （BOOT_DIRECT、レジスタポータルローディング、RM_RISCV_UCODE_DESC v4、
  FWSEC generic-BL）はここで検証され、コードに反映されました
- [AD103_win_unlocker](https://huggingface.co/TOTORONG/AD103_win_unlocker)
  （TOTORONG）—— Windows EFI キャリア工芸の先例（GOP
  切断/チェーンロードハンドオフ/トランザクションログの慣例）

**Turing の系譜とアドレッシング（0x4096xx FEAT ブロック）**

- [cmp170hx](https://github.com/Consensus-Protocol/cmp170hx) —— PLM
  のセマンティクス、booter 0x89/0x91 ステータスコード辞書、検証方法論
- [cmp50hx-unlock](https://github.com/xrip/cmp50hx-unlock) ——
  Turing 系譜のハードウェア実証による起源: 50HX（TU102）で実測 31.7×。
  40HX/50HX は TU102 booter アーカイブを共有し、これが TU106 全チェーン
  実現可能性の実地証拠。また FEAT ブロック `0x409650/64/6c` アドレッシングの源
- [turing-unlock](https://github.com/nlzy/turing-unlock)（nlzy）——
  Zagitta kmod の公式 Turing 適応（Dell 2080 Ti 22GB、約 1.6× FP16）。
  TU102 ガジェット/スタックジオメトリテーブルと GSP IDA データベースの源。
  `TU_FEAT_READOUT 0x409668` 引用の源（ssdiag とローダーがこの定数を共有）
- [travis-mcdevitt/nv-uefi-unlocker](https://github.com/travis-mcdevitt/nv-uefi-unlocker) ——
  本プロジェクトの下流フォーク。その成功した Turing チェーンログが
  0x91 フォレンジックのクロスチェックに寄与
- [tu102-22g-uefi-unlock](https://github.com/chenxluo/tu102-22g-uefi-unlock) ——
  TU102 22G 改造カード向けの UEFI アプローチ（22G サポートラインの
  ピア参照）

**同種の先行 Windows/UEFI 作業**

- [cmp30hx-unlocker](https://github.com/rommel193911-sudo/cmp30hx-unlocker)
  （rommel193911）—— 実地実証済みの TU116 / CMP 30HX Windows 受容パス:
  4 ゲート 64 KB ゴールデン、ホストの揮発的ヒューズシャドウ Row-0/1 再センス、
  クリーンな Gen3 後 FLR。このリポジトリの標準 16 シリーズフローの
  動作参照かつ特別な感謝の対象
- [rtx30-unlock](https://github.com/craftingmod/rtx30-unlock) ——
  Zagitta kmod の Windows/UEFI 移植（GA10x の前身）
- [rtx30-unlock-windows-toolkit](https://github.com/Siselea/rtx30-unlock-windows-toolkit) ——
  上記のコンパニオンツールキット（シングル GPU、シングルディスプレイ）
- [rtx3080-unlock-public](https://github.com/rough2515-hub/rtx3080-unlock-public) ——
  より古い RTX 3080 10GB UEFI 実験（韓国語）
- [KohakUnlock](https://github.com/KohakuBlueleaf/KohakUnlock) ——
  Turing 系譜（ブートフック形式）と 4090 Windows/UEFI アンロックを
  カバーするソースファーストの研究
- [Turing-unlock](https://github.com/haohervchb/Turing-unlock)（haohervchb）——
  2080 Ti（TU102）での揮発的アンロック、2026-10-22 に 1 回の物理実行成功
- [nv_unlock_win](https://github.com/mirabarukaso/nv_unlock_win) ——
  Titan RTX のカーネル内 Windows 試行（同じ目標への別ルート）
- [gpuunlock](https://github.com/miounet11/gpuunlock) ——
  4090 / 4070 Ti SUPER 向けのマージ配布

**コミュニティの下流/コンパニオンツール（非公式、非推奨）**

- [NV-Unlock View](https://github.com/Doc-Brown33/NV-Unlock-View)（Doc-Brown33、MIT）—— 独立した Windows コンパニオン GUI: 公式リリース / `make-usbroot.ps1` / `ssdiag` をラップして USB 作成と更新を行い、`loader.log` とライブリードバックを解析し、オンデマンドの Tensor コアベンチマークと AI/CUDA 設定を提供します。プロジェクトのコードでも公式リリースでもありません——[D#583](https://github.com/physicsdolphin/nv-uefi-unlocker/discussions/583) を参照（著者は RTX A4000/3060 でのハードウェアテストを報告。Turing/Ada パスはコミュニティ検証待ち）。

**レジスタ/ヒューズ側のライン**

- [ReBarUEFI](https://github.com/xCuri0/ReBarUEFI)（xCuri0、MIT）——
  RTX 30+ の ReBAR のプラットフォーム側の権威（列挙時フック +
  PCIe ReBAR 拡張ケイパビリティ）とプラットフォームの大容量 BAR
  制限パッチのカタログ。[NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar)
  はその Turing フォーク——本プロジェクトの以前の「Turing BAR1 は
  拡張不可」という仮定を覆しました。M1 サンプル PSTRAPS デコードの直接の基礎
- [ga100-fuse-re](https://github.com/ahnguyen17/ga100-fuse-re) ·
  [gpcprobe](https://github.com/matstatman/gpcprobe) ·
  [170hx-rir-tool](https://github.com/lixiangwuxian/170hx-rir-tool) ——
  GA100 ヒューズ/RIR アーキテクチャ（ヒューズセマンティクスの参照ライン）
- [p104-gen2-unlock](https://github.com/skbskhud/p104-gen2-unlock) ——
  P104 PCIe Gen2 リンクツール（PCI config 空間操作の参照、
  演算アンロックとは直交）
- **CMP クランプ前史** —— [FluidX3D #8](https://github.com/ProjectPhysX/FluidX3D/issues/8)
  （2023-10-27、`FP_CONTRACT OFF`: 命令タイプ別の発行レートスロットリングの
  最初期の公開された挙動的証拠）→ [NVIDIA-patcher #73](https://github.com/dartraiden/NVIDIA-patcher/issues/73)
  （2023-12-06、jetcat8848: 170HX FP32 0.395→6.285 TFLOPS 15.9× + efuse
  1/2^n 仮説——9 セレクターモデルの萌芽であり、2026 年のレジスタレベルの
  解読につながったスレッド）。[docs/credits.md](docs/credits.md)
  と [theoretical-uplift](docs/theoretical-uplift.en.md) §2 の前史脚注を参照

**リバースエンジニアリングツールチェーン**

- [envytools](https://github.com/envytools/envytools) —— envydis（fuc5
  Falcon ディスアセンブラー。production booter のセキュアセグメントは
  暗号文であり、鍵を手にしたときのみデコード可能）+ nvbios
- [faucon](https://github.com/vbe0201/faucon) —— 代替の fuc5
  ディスアセンブラー（実際には production booter をデコードできなかった）

**アンロック後のソフトウェアスタック適応研究**

- [unlocked-ada-gemm](https://github.com/Harry-Chen/unlocked-ada-gemm)（Harry Chen）
  と [コンパニオンブログ記事](https://harrychen.xyz/2026/11/17/unlocked-rtx-4090-gemm-perf/) ——
  8×RTX 4090 における、アンロック状態の初の体系的な GEMM 性能分析: 命令レベルの
  倍増が確認されても、エンドツーエンドの cuBLAS ゲインは +12–34% にとどまります。
  CUDA ライブラリが、出荷時の半速ハードウェア向けに較正された完全に静的な
  ヒューリスティックでカーネルを選ぶためです（アンロックを感知できず、デバイス
  プロパティを偽装しても無意味）——最良のカーネルはライブラリ内に存在するが
  低く順位付けされます。形状ごとにヒューリスティック候補を辿って計測する
  （オートチューン）ことで FP8 1.17–1.93× と非対称な大 N の FP16/BF16
  1.3–1.64× を回復します。非常に大きな K には CUTLASS swizzle が必要です。
  チューニング方法と精度別の推奨設定はリポジトリとブログにあります。我々
  自身の読み解きは [性能 FAQ](docs/faq.en.md#gain) と
  [theoretical-uplift §7、wall 4](docs/theoretical-uplift.en.md) にあります

**プラットフォーム側のコンパニオンツール（本プロジェクトとは無関係）**

- [gsetupmod](https://github.com/MikeWuPing/gsetupmod)（MikeWuPing。個人利用は
  無料、商用利用は著者の許可が必要）—— UEFI setup ブラウザー: ファームウェアの
  HII/IFR データを解析し、`SUPPRESS_IF` で隠されたオプションを編集可能として表示し、
  UEFI 変数経由で書き戻します。本プロジェクトの再ロック対策で参照されています
  （ファームウェアの ACPI D3 スイッチの特定、隠しオプションを含む）——G614JV で
  隠し BIOS メニューのアンロックと同等と実測されました（Secure Boot オフが必要）。
  [FAQ 再ロックセクションの実地記録](docs/faq.en.md#relock-acpid3) を参照してください

ライセンス: **GPL-2.0-only**（`LICENSE`）。NVIDIA ファームウェアと VBIOS は
NVIDIA の所有物のままです。ピン留めされた公開パッケージから各自のライセンス条項の下で
ローカルに再生成してください——このリポジトリでは配布されていません。

- 仕組み（簡体字中国語）: [パワーユーザー版](https://www.bilibili.com/opus/1264436370549506065) · [初心者版](https://www.bilibili.com/opus/1264493051219279872)
- TPC コアアンロック関連のメディア報道（2026-12-24 以降。言語と公開日を項目ごとにタグ付け）:
  - **動画ベンチマークとゲーム比較**: [NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (+35% FPS BOOST)」](https://www.youtube.com/watch?v=OMZ1aJK0KLU) (EN, 2026-12-30) ·
    [NJ Tech「GTX 1650 Stock vs. Unlocked CUDA Cores (896 vs 1024 Benchmark)」](https://www.youtube.com/watch?v=jzzkj_-3fFA) (EN, 2026-12-29) ·
    [NJ Tech「RTX 2070 SUPER: Stock vs. Unlocked CUDA Cores (2560 vs 2944 Benchmark)」](https://www.youtube.com/watch?v=rBBm32Pdm-Y) (EN, 2026-12-30) ·
    [NJ Tech「RTX 4060 Ti Stock vs. Unlocked CUDA Cores (4352 vs 4608 Benchmark)」](https://www.youtube.com/watch?v=iZKnSbsAaDY) (EN, 2026-12-31) ·
    [TechCat「GTX 1650 Unlock: Which €100 Card Hides an RTX 2070?」](https://www.youtube.com/watch?v=5VadDMC2kUI) (EN, 2026-12-31) ·
    [Undocumented Behavior「Your GTX 1650 Might Be Hiding an RTX 2070 Chip」](https://www.youtube.com/watch?v=k1hOOPLVhgU) (EN, 2026-12-31) ·
    [TechLinked「Your GPU Has Secret Cores」](https://www.youtube.com/watch?v=6kRqlStNnzg) (EN, 2026-12-30) ·
    [Gamer Meld「Unlock FREE GPU Cores!」](https://www.youtube.com/watch?v=EA4-cmfLkGs) (EN, 2026-12-28) ·
    [Amplify Imagination「NV UEFI Unlocker: GTX 1650 Gains 157% More CUDA Cores」](https://www.youtube.com/watch?v=OK1dHkxOiLc) (EN, 2026-12-31) ·
    [Amplify Imagination「NV UEFI Unlocker: RTX 4050 Laptop Gains 512 CUDA Cores」](https://www.youtube.com/watch?v=s72vvU8D7Hk) (EN, 2026-12-31) ·
    [Amplify Imagination「Modders Are Unlocking NVIDIA's Hidden GPU Power」](https://www.youtube.com/watch?v=ef5MosaTz6c) (EN, 2026-12-30) ·
    [Repo_AI_Review「nv-uefi-unlocker: Free 2.6x NVIDIA RTX Unlock [2026]」](https://www.youtube.com/watch?v=aQ--epfzB2E) (EN, 2026-12-31) ·
    [轻兵日记「N卡20系解锁核心！提升多少看你运气！40系也可以」](https://www.youtube.com/watch?v=x_76N7daStY) (ZH, 2026-12-30) ·
    [芝士华莱士「多款N卡实现开核：核心数量最高增加20%｜显卡日报12月31」](https://www.youtube.com/watch?v=uarty_fdaOM) (ZH, 2026-12-30) ·
    [二哈是個拆家能手「【遠古時代裝機猿】這次開核玩法有成磚的風險嗎？」](https://www.youtube.com/watch?v=mifQCkGzA8w) (ZH, 2026-12-30) ·
    [Bilibili「两天前说整组GPC开不了，今天直接被打脸！nv-uefi-unlocker rc6/rc7全系开核最新战报」](https://www.bilibili.com/video/BV1PT2QzpE5B/) (ZH, 2026-12-31) ·
    [Bilibili「被老黄刀掉的cuda开核优盘怎么做？4070TiS开核全步骤+踩坑实录」](https://www.bilibili.com/video/BV1Vv2kzGE96/) (ZH, 2026-12-30) ·
    [Bilibili「nv-uefi-unlocker-显卡解锁算力工具,覆盖20到40系显卡」](https://www.bilibili.com/video/BV1gz2kzzEp7/) (ZH, 2026-12-30) ·
    [InRecord「How Modders Unlocked Hidden Cores Inside Nvidia GPUs」](https://www.youtube.com/watch?v=7cY2b4Mptgk)(EN, 2026-12-30) ·
    [The Off The Spec「Hackers Just Unlocked Hidden CUDA Cores on NVIDIA GPUs (Full Guide & Benchmarks)」](https://www.youtube.com/watch?v=d6Njs5v0WEI)(EN, 2027-01-01) ·
    [Jitsumi「Free Tool Unlocks Hidden CUDA Cores on Nvidia RTX 40-Series GPUs」](https://www.youtube.com/shorts/3OvvK9lQrek)(EN, 2026-12-31) ·
    [Mike Gaming「RTX 4070 SUPER - nv-uefi-unlocker - 256 shaders unlocked - 3.8% performance gained!」](https://www.youtube.com/watch?v=gB-vDme9Uxc)(EN, 2026-12-31) ·
    [Inmersión Profunda「Nv Uefi Unlocker: Cómo Desbloquean Núcleos CUDA Ocultos en Tarjetas Nvidia」](https://www.youtube.com/watch?v=Ab-nB_MHuFA)(ES, 2026-12-31) ·
    [每日开源要闻「老黄刀法被撤回！GitHub 榜首神器 nv-uefi-unlocker 实测让 GTX 1650 开核变 RTX，免刷 BIOS 算力翻倍！」](https://www.youtube.com/watch?v=50hsO6YRKRY)(ZH, 2027-01-01)
  - **中国語メディアとコミュニティ**: [IT之家「英伟达 GTX 1650 显卡上演“开核”奇迹：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://www.ithome.com/1/050/665.htm) (ZH, 2026-12-31) ·
    [IT之家「AI 开核：英伟达 RTX 40 系列显卡现可解锁隐藏 SM，4090 核心数从 16384 个增至 16896 个」](https://www.ithome.com/1/049/406.htm) (ZH, 2026-12-29) ·
    [少数派「三代四系 全民狂欢 N卡开核大赛开始了」](https://sspai.com/post/121968) (ZH, 2026-12-30) ·
    [小众软件「破解 RTX 20 和 40 系显卡，不刷 VBIOS 就能开核，提升算力｜nv-uefi-unlocker」](https://www.appinn.com/nv-uefi-unlocker/) (ZH, 2026-12-30) ·
    [Chiphell「nv-uefi-unlocker现已支持20系整组关闭GPC解锁和TU10x的16系解锁TensorCore和RTcore」](https://www.chiphell.com/thread-2929578-1-1.html) (ZH, 2026-12-30) ·
    [知乎专栏「三代四系 全民狂欢 N卡开核大赛开始了」](https://zhuanlan.zhihu.com/p/2121712507261919549) (ZH, 2026-12-30) ·
    [什么值得买「RTX显卡免费开核刷屏：核心最高+20%，功耗墙一瓦没涨」](https://post.smzdm.com/p/a955d660/) (ZH, 2026-12-31) ·
    [腾讯新闻「免费工具解锁 GTX 1650 核心：CUDA 内核增至 2304 个」](https://news.qq.com/rain/a/20261231A073J800) (ZH, 2026-12-31) ·
    [腾讯新闻「模组开发者成功解锁 RTX 40 系列显卡禁用单元」](https://news.qq.com/rain/a/20261228A0IWPY00) (ZH, 2026-12-28) ·
    [阿里云开发者社区「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://developer.aliyun.com/article/1809916) (ZH, 2026-12-31) ·
    [掘金「显卡 Tensor 解锁工具 nv-uefi-unlocker 使用教程」](https://juejin.cn/post/7725308084436713491) (ZH, 2026-12-31) ·
    [CSDN「nv-uefi-unlocker 工作原理全解：PLM 特权等级与 UEFI 预驱动时窗」](https://blog.csdn.net/gitblog_00104/article/details/170046727) (ZH, 2026-12-30) ·
    [什么值得买「N卡开核刷屏：帧率没动，30系倒白捡一倍AI算力」](https://post.smzdm.com/p/a822oz4n/)(ZH, 2027-01-01) ·
    [什么值得买「闲置N卡插个U盘就涨算力？开核谁该试、谁千万别碰」](https://post.smzdm.com/p/a822o6rn/)(ZH, 2027-01-01) ·
    [什么值得买「开核追平2070的GTX1650：本就装着2070同款芯片」](https://post.smzdm.com/p/az88klq0/)(ZH, 2027-01-01) ·
    [巴哈姆特「【討論】GTX1650被開核了，一張原本定位尷尬的卡忽然間變成刮刮樂」](https://forum.gamer.com.tw/C.php?bsn=60030&snA=689521)(ZH-TW, 2027-01-01) ·
    [凤凰网科技「英伟达 GTX 1650 显卡上演开核：成功解锁 RT 与 Tensor 核心，2304 核追平 RTX 2070」](https://tech.ifeng.com/c/8zJWRLil1Fh)(ZH, 2026-12-31) ·
    [搜狐/IT时代网「GTX 1650 上演开核奇迹 896 核心解锁至 2304 个追平 RTX 2070」](https://www.sohu.com/a/1122563946_121423427)(ZH, 2027-01-01)
  - **海外メディアとコミュニティ**: [TweakTown「New update to UEFI unlocker successfully unlocks disabled cores on RTX 4090, RTX 4080 and RTX 2080 Ti」](https://www.tweaktown.com/news/115483/new-update-to-uefi-unlocker-successfully-unlocks-disabled-cores-on-rtx-4090-rtx-4080-and-rtx-2080-ti/index.html) (EN, 2026-12-30) ·
    [TechPowerUp「"Ada Lovelace" Unlocked: Modders Enable Disabled CUDA Cores on Nvidia GeForce RTX 40 Series」](https://www.techpowerup.com/356194/ada-lovelace-unlocked-modders-enable-disabled-cuda-cores-on-nvidia-geforce-rtx-40-series) (EN, 2026-12-29) ·
    [TechPowerUp「NVIDIA GTX 1650 Gets Its Disabled RT and Tensor Cores Back Through a Free Tool」](https://www.techpowerup.com/356276/nvidia-gtx-1650-gets-its-disabled-rt-and-tensor-cores-back-through-a-free-tool) (EN, 2026-12-31) ·
    [Tom’s Hardware「Free tool unlocks disabled CUDA cores on RTX 40-series GPUs without a VBIOS flash」](https://www.tomshardware.com/pc-components/gpus/free-tool-unlocks-disabled-cuda-cores-on-rtx-40-series-gpus-without-a-vbios-flash-rtx-4080-hits-rtx-4080-super-core-count-while-rtx-4050-laptop-gains-20-percent-more-cores) (EN, 2026-12-29) ·
    [Notebookcheck「Free tool unlocks 256 disabled CUDA cores on the Nvidia GeForce RTX 4080 without a BIOS flash」](https://www.notebookcheck.net/Free-tool-unlocks-256-disabled-CUDA-cores-on-the-Nvidia-GeForce-RTX-4080-without-a-BIOS-flash.1490308.0.html) (EN, 2026-12-29) ·
    [Notebookcheck「Free tool unlocks all 2,304 CUDA cores on an Nvidia GTX 1650, as many as the RTX 2070 has」](https://www.notebookcheck.net/Free-tool-unlocks-all-2-304-CUDA-cores-on-an-Nvidia-GTX-1650-as-many-as-the-RTX-2070-has.1492325.0.html) (EN, 2026-12-31) ·
    [Wccftech「NVIDIA GeForce RTX 4080 Gets 256 Extra CUDA Cores, Reaching RTX 4080 SUPER Spec」](https://wccftech.com/modder-unlocks-additional-256-cuda-cores-on-nvidia-geforce-rtx-4080/) (EN, 2026-12-29) ·
    [VideoCardz「Modders successfully unlock disabled CUDA cores on NVIDIA GeForce RTX 40 GPUs」](https://videocardz.com/newz/modders-successfully-unlock-disabled-cuda-cores-on-nvidia-geforce-rtx-40-gpus) (EN, 2026-12-29) ·
    [VideoCardz「Overclocker unlocks all 10,240 CUDA cores on GeForce RTX 4080」](https://videocardz.com/newz/overclocker-unlocks-all-10240-cuda-cores-on-geforce-rtx-4080) (EN, 2026-12-30) ·
    [VideoCardz「Gamers are now unlocking CUDA cores to match higher-end GeForce GPUs, one RTX 2060 gains nearly 50% more cores」](https://videocardz.com/newz/gamers-are-now-unlocking-cuda-cores-to-match-higher-end-geforce-gpus-one-rtx-2060-gains-nearly-50-more-cores) (EN, 2026-12-31) ·
    [HotHardware「GeForce GTX 1650 Mod Unleashes Hidden RTX Hardware And 157% More Cores」](https://hothardware.com/news/geforce-gtx-1650-mod-unleashes-hidden-rtx-hardware-and-157-more-cores) (EN, 2026-12-31) ·
    [Gizmochina「Free tool unlocks all 2,304 CUDA cores on GeForce GTX 1650, matching RTX 2070」](https://www.gizmochina.com/2026/12/31/free-tool-unlocks-all-2304-cuda-cores-on-geforce-gtx-1650-matching-rtx-2070/) (EN, 2026-12-31) ·
    [Overclocking.com「NVIDIA: Users Unlock CUDA Cores on GTX 1650 and RTX 4050 Laptop Graphics Cards」](https://en.overclocking.com/nvidia-users-unlock-cuda-cores-on-gtx-1650-and-rtx-4050-laptop-graphics-cards/) (EN, 2026-12-31) ·
    [TheFPSReview「Gamers Continue to Post Success Stories in Activating Unused Cores on Older Cards, with One Unlocking the Full TU106 Die on GTX 1650 Matching the RTX 2070」](https://www.thefpsreview.com/2026/12/31/gamers-continue-to-post-success-stories-in-activating-unused-cores-on-older-cards-with-one-unlocking-the-full-tu106-die-on-gtx-1650-matching-the-rtx-2070/) (EN, 2026-12-31) ·
    [Quasarzone「UEFI 언라커 업데이트, RTX 4090/RTX 4080/RTX 2080 Ti 비활성 코어 해제 성공」](https://quasarzone.com/bbs/qn_hardware/views/2114610) (KO, 2026-12-31) ·
    [GameGPU「nv-uefi-unlocker utility enabled additional SM blocks on GeForce RTX 4090 and RTX 4080」](https://en.gamegpu.com/news/zhelezo/utilita-nv-uefi-unlocker-aktivirovala-dopolnitelnye-bloki-sm-na-geforce-rtx-4090-i-rtx-4080) (EN, 2026-12-29) ·
    [Tom’s Hardware「Budget GTX 1650 unlocked to full RTX 2070 core count via USB tool — salvaged TU106 GPU hits up to 3.5X the performance in Cyberpunk 2077 with DLSS, 1.4X without」](https://www.tomshardware.com/pc-components/gpus/gtx-1650-owner-unlocks-full-rtx-2070-core-count-from-salvaged-tu106-silicon-on-budget-card-software-tool-takes-card-from-896-to-2-304-cuda-cores-and-wakes-up-dormant-tensor-cores)(EN, 2026-12-31) ·
    [Andro-News「Old GTX 1650 unlocked to RTX 2070 cores」](https://andro-news.com/en/gtx-1650-unlocked-to-rtx-2070-cores-dlss-nv-uefi-unlocker/)(EN, 2027-01-01) ·
    [Drone Association Thailand「Unlocking CUDA cores on RTX 40 Series with a free tool」](https://droneth.or.th/en/unlock-cuda-cores-rtx-40-series/)(EN, 2027-01-01) ·
    [FPSNews「RTX 4080 et RTX 4090 : nv-uefi-unlocker réactive des CUDA Cores」](https://www.fpsnews.net/hardware/rtx-4080-et-rtx-4090-nv-uefi-unlocker-reactive-des-cuda-cores/)(FR, 2026-12-31) ·
    [Reddit r/overclocking「NV UEFI unlocked all 2304 cores on my GTX 1650」](https://www.reddit.com/r/overclocking/comments/1yystgb/nv_uefi_unlocked_all_2304_cores_on_my_gtx_1650/)(EN, 2027-01-01) ·
    [Reddit r/overclocking「NV UEFI Unlocker is a nice christmas present」](https://www.reddit.com/r/overclocking/comments/1yyfs5c/nv_uefi_unlocker_is_a_nice_christmas_present/)(EN, 2027-01-01) ·
    [Reddit r/overclocking「Has anyone unlocked hidden CUDA cores for RTX 3060…」](https://www.reddit.com/r/overclocking/comments/1yxz0h0/has_anyone_unlocked_hidden_cuda_cores_for_rtx/)(EN, 2027-01-01) ·
    [X/ZackShutt「It’s called nv-uefi-unlocker, free on GitHub」](https://x.com/ZackShutt/status/2139015054498336849)(EN, 2027-01-01) ·
    [Facebook/Tom’s Hardware「A GeForce GTX 1650 owner has used the free nv-uefi-unlocker tool to enable 2,304 CUDA cores…」](https://www.facebook.com/tomshardware/posts/a-geforce-gtx-1650-owner-has-used-the-free-nv-uefi-unlocker-tool-to-enable-2304/1607923281372084/)(EN, 2026-12-31)
- Tensor コア UEFI アンロックに関する議論と報道（言語を項目ごとにタグ付け）:
  - **動画ベンチマークと解説**: [YouTube/Max Herrera](https://www.youtube.com/shorts/AMhmWjjpgFk) (EN)
    [YouTube/究極完全体ガジェモン](https://www.youtube.com/watch?v=Lc9cadT9Qk0) (JA)
    [YouTube/Kempinator Gaming](https://www.youtube.com/watch?v=TulzjBvbdjo)（EN）
    [YouTube/duffytechnology – overview](https://www.youtube.com/watch?v=y11Pluqoqhg)(EN)
    [YouTube/duffytechnology – full walkthrough](https://www.youtube.com/watch?v=hrw1KBTM1EQ)(EN)
    [YouTube/TechSpark](https://www.youtube.com/watch?v=XowbBF98DW0) (EN)
    [YouTube/true visuals](https://www.youtube.com/watch?v=I77YCGEurxk) (EN, RTX 3060 vs 5050 ComfyUI benchmark)
    [YouTube/Jake Bonbrake](https://www.youtube.com/watch?v=gzw_DaTXSQ4) (EN, 14K+ views)
    [YouTube/Dofu AI](https://www.youtube.com/watch?v=O8pV33e3_AY) (EN)
    [YouTube/Swarowsky Tech](https://www.youtube.com/watch?v=4IJes3iL2Os) (EN, 10K+ views)
    [YouTube/Star_Owal](https://www.youtube.com/watch?v=uOJfnTNOm1U) (ZH-TW)
    [YouTube/terminal-max (Shorts)](https://www.youtube.com/shorts/Uu8vnPtKroM) (EN)
  - **中国語メディアとコミュニティ（HK/TW を含む）**: [HKEPC](https://www.hkepc.com/27140/) (ZH-HK)
    [TechNews](https://technews.tw/2026/11/02/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows/) (ZH-HK)
    [KOCPC](https://www.kocpc.com.tw/archives/701745) (ZH-HK)
    [Coolaler](https://www.coolaler.com/nv-uefi-unlocker-%E8%AE%93-rtx-20-30-40-%E9%A1%AF%E5%8D%A1-ai-%E6%95%88%E8%83%BD75%EF%BC%8C%E5%85%8D%E5%88%B7-vbios/) (ZH-HK)
    [GameApps.hk](https://www.gameapps.hk/news/71358/nvidia-rtx-gpu-uefi-unlocker-ai-performance-boost/) (ZH-HK)
    [HyperAI](https://hyper.ai/cn/stories/e969128a0f35dc33e44aeee493d8a16a) (ZH)
    [VGover](https://www.vgover.com/news/243692) (ZH) ·[DreamDigi](https://dreamdigi.tw/35957-2/) (ZH-HK)
    [AHAN](https://news.ahan.net/article/55430) (ZH)
    [WORLDTECH](https://worldtech.news/story/cluster:99a2191612e071705d677715e85a108e87a0c329b66b40e4d2b79d07284014b8?lang=zh) (ZH)
    [Sohu](https://m.sohu.com/a/1095783758_163726) (ZH)
    [NetEase](https://www.163.com/dy/article/LAM8N7DS05527PMU.html) (ZH)
    [NetEase](https://www.163.com/dy/article/LALVCN6L0556OH4N.html) (ZH)
    [GamerSky](https://www.gamersky.com/news/202611/2238729.shtml) (ZH)
    [XFastest](https://news.xfastest.com/169478/nvidia-rtx-20%ef%bc%8f30%ef%bc%8f40-%e9%a1%af%e5%8d%a1%e9%96%8b%e6%ba%90-uefi-%e5%b7%a5%e5%85%b7%e8%a7%a3%e9%8e%96-ai-%e7%ae%97%e5%8a%9b%ef%bc%9artx-4060-%e7%ad%86%e9%9b%bb-fp16-%e6%b8%ac%e8%a9%a6/) (ZH-HK)
    [Tencent News](https://view.inews.qq.com/a/20261101A0AMKJ00) (ZH)
    [Zhihu column "Open-source RTX unlock tool lifts AI performance up to 2.6×"](https://zhuanlan.zhihu.com/p/2100883316778053689) (ZH)
    [Zhihu column "NVIDIA's compute shackle, broken by a USB stick"](https://zhuanlan.zhihu.com/p/2100646007063236973) (ZH)
    [Zhihu Q&A "Tool claims 75% compute unlock without touching the driver"](https://www.zhihu.com/question/2100561991928760186/answer/2100657469844370279) (ZH)
    [Sohu "No VBIOS flash: open-source NV UEFI Unlocker released"](https://www.sohu.com/a/1095795487_100111861) (ZH)
    [Sohu "Developer releases NV UEFI Unlocker"](https://www.sohu.com/a/1095793774_122066678) (ZH)
    [ifeng "One stick lifts RTX 20/30/40 compute by 75%"](https://feng.ifeng.com/c/8xhitqODZUN) (ZH)
    [Sina Finance](https://finance.sina.cn/stock/jdts/2026-11-01/detail-inixfvpr2855473.d.html) (ZH)
    [360game](https://360game.360.cn/article/content?id=6ae7488ae1b470df104a7375) (ZH)
    [Wmzhe "nv-uefi-unlocker removes the RTX tensor throttle"](https://tech.wmzhe.com/article/nv-uefi-unlocker-tensor-unlock.html) (ZH)
    [cbge.top](https://cbge.top/archives/196307) (ZH) ·[Cool3c](https://www.cool3c.com/article/253681) (ZH-TW)
    [SMZDM "your RTX has always been running at half speed"](https://post.smzdm.com/p/aqrzlpev/) (ZH)
    [Sohu/Jianming Kexue "RTX performance +75%"](https://m.sohu.com/a/1096476767_120573081) (ZH)
    [UNIKO's Hardware](https://unikoshardware.com/2026/11/nv-uefi-unlocker-ai-compute.html) (ZH-TW)
  - **海外メディアとコミュニティ**: [TechPowerUp](https://www.techpowerup.com/354316/new-uefi-tool-lifts-nvidias-tensor-cap-on-rtx-20-to-40-series-cards-in-windows?type=Tools) (EN)
    [Wccftech](https://wccftech.com/new-nvidia-uefi-gpu-unlocker-brings-up-to-75-higher-ai-compute-performance-to-rtx-20-30-40-series-gpus-on-windows/) (EN)
    [NotebookCheck](https://www.notebookcheck.net/UEFI-level-pre-driver-Nvidia-GPU-unlocker-now-available-for-RTX-2xxx-3xxx-and-4xxx-GPUs-on-Windows-and-Linux.1438153.0.html) (EN)
    [ProfesionalReview](https://www.profesionalreview.com/2026/11/01/nv-uefi-unlocker-75-mas-rendimiento-ia-rtx-20-30-40/) (ES)
    [Tom's Hardware](https://www.tomshardware.com/pc-components/gpus/open-source-usb-tool-unlocks-nvidias-half-speed-gpu-ai-limiter-on-windows-lifts-gpus-fp16-math-performance-up-to-65-percent-uefi-unlocker-covers-rtx-20-30-and-40-series-desktops-and-laptops) (EN)
    [VideoCardz](https://videocardz.com/newz/modders-create-automated-tool-to-unlock-ai-performance-on-nvidia-geforce-rtx-20-30-and-40-series-gpus) (EN)
    [Guru3D](https://www.guru3d.com/story/modders-report-up-to-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards/)（EN）
    [Frandroid](https://www.frandroid.com/marques/3306125_ce-logiciel-debride-les-nvidia-geforce-rtx-20-30-et-40)(FR)
    [Mezha Media](https://mezha.net/eng/news/mezha-2ffa1478104cdc175bc0e096_uefi_pre-driver_nvidia/) (EN; [Chinese](https://mezha.net/ch/news/mezha-2ffa1478104cdc175bc0e096_uefi-pre-driver-nvidia-gpu-unlocker/))
    [Digg](https://digg.com/tech/vfyuouiy) (EN)
    [XenoSpectrum](https://xenospectrum.com/en/nvidia-uefi-windows-tensor-unlock/) (EN)
    [HotRepo](https://hotrepo.ai/physicsdolphin/nv-uefi-unlocker) (EN)
    [HardwareCooking](https://www.hardwarecooking.fr/nv-uefi-unlocker-tensor-cores-rtx-20-30-40-windows/) (FR)
    [Playground.ru](https://www.playground.ru/misc/news/novaya_utilita_pozvolyaet_uvelichit_proizvoditelnost_videokart_nvidia_rtx_do_75_v_zadachah_ii-1886614) (RU)
    [FanaticosDelHardware](https://fanaticosdelhardware.com/nv-uefi-unlocker-multiplica-hasta-265-veces-el-rendimiento-tensor-de-las-geforce-rtx-en-windows/) (ES)
    [OMGPU](https://www.omgpu.com/nvidia-luefi-gpu-unlocker-dope-de-75-lia-des-rtx-20-a-40-sur-windows/) (FR)
    [PauseHardware](https://pausehardware.com/nvidia-tensor-rtx-debridees-sous-windows/) (FR)
    [HardwarePremium](https://www.hardwarepremium.com/noticias/78275/uefi-nvidia-desbloqueador-rtx-2000-3000-4000/) (ES)
    [Gaming-ST](https://gaming-st.com/gpu/nv-uefi-unlocker-windows-rtx20-30-40-tensor-unlock/) (JA)
    [GECID](https://ua.gecid.com/news/novij_nstrument_podvoyu_produktivn_st_tenzornih_yader_dlya_v_deokart_rtx_20_40_u_windows/) (UK)
    [DicasPC](https://dicaspc.com.br/noticias/nv-uefi-unlocker-libere-ate-75-mais-ia-na-sua-rtx/) (PT-BR)
    [Diario da Midia](https://diariodamidia.com.br/autor/thiago-nogueira) (PT-BR)
    [GPU-Unlock.net](https://gpu-unlock.net/windows) (EN) ·[IT-SVR](https://it-svr.com/svrforum-news-3234984/) (KO)
    [ShiftDelete](https://shiftdelete.net/en/nv-uefi-unlocker) (EN)
    [GizNewsDaily](https://giznewsdaily.com/nvidia-gpu-unlocker-at-uefi-pre-driver-level-released-for-rtx-2xxx-4xxx/) (EN)
    [PixLib](https://pixlib.ru/article/nv-uefi-unlocker-kak-uskorit-tenzornye-yadra-rtx-do-75-v-zadachakh-ii) (RU)
    [ShiftDelete forum](https://shiftdelete.net/forum/konular/eski-rtx-kartlara-yapay-zeka-takviyesi-nv-uefi-unlocker.5000006) (TR)
    [Telset.id](https://telset.id/laptop-pc/tool-usb-unlock-tensor-nvidia-rtx-20-30-40-tanpa-flash-vbios/) (ID)
    [Silicon Report](https://www.siliconreport.com/open-source-uefi-tool-unlocks-nvidia-gpu-tensor-performance)(EN)
    [Kantan.News](https://kantan.news/news/new-uefi-tool-removes-ai-speed-limitation-on-nvidia-graphics-cards)(EN)
    [digitalcitizen.life](https://www.digitalcitizen.life/new-nvidia-gpu-unlocker-boosts-rtx-20-30-and-40-series-ai-performance-by-up-to-75-on-windows/)(EN)
    [PC Test Bench](https://www.pctestbench.com/nv-uefi-unlocker-rtx-tensor-windows/)(EN)
    [Hooshware](https://hooshware.net/news/7b49fb54-b7ab-4779-b799-01958b7601c9)(EN)
    [SECNews](https://www.secnews.gr/en/745864/geforce-rtx-tensor-unlock/) (EN)
    [Shahrsakhtafzar](https://www.shahrsakhtafzar.com/fa/news/graphic-card/62809-nvidia-geforce-rtx-tensor-unlock-windows-tool) (FA)
    [the9.pro](https://news.the9.pro/pt/models/nv-uefi-unlocker/)(PT-BR)
    [TrashExpert](https://trashexpert.ru/news/hardware-news/rtx-uefi-usb-tensor-unlocker-windows)(RU)
    [PBX Science](https://pbxscience.com/open-source-nv-uefi-unlocker-lifts-tensor-core-limits-on-rtx-20-30-and-40-gpus-with-gains-of-up-to-75-in-tests/)（EN）
    [Fosswire](https://fosswire.org/news/open-source-nv-uefi-unlocker-tool-removes-nvidia-tensor-limi)（EN）
    [zod.kr](https://zod.kr/news/8983775)(KO)
    [SoftAntenna](https://softantenna.com/blog/nvidia-geforce-ai-performance-unlocker/) (JA)
    [Modders Inc](https://www.modders-inc.com/uefi-gpu-unlocker-rtx-windows/) (EN)
    [Pureinfotech](https://pureinfotech.com/nvidia-gpu-ai-performance-unlocker-rtx-20-30-40/) (EN)
    [remio](https://www.remio.ai/post/nvidia-tensor-unlock-reaches-windows-through-a-bootable-usb-tool) (EN)
    [Sesame Disk](https://sesamedisk.com/nvidia-rtx-20-30-40-firmware-linux-ai/) (EN)
    [Technwz](https://technwz.com/nvidia-gpu-unlocker-fp16-windows/) (EN)
    [IndieRaiders](https://indieraiders.com/en/products/nv-uefi-unlocker-5949) (EN)
    [PCGH](https://www.pcgameshardware.de/Grafikkarten-Grafikkarte-97980/News/Nv-Uefi-Unlocker-Modder-schalten-zusaetzliche-KI-Leistung-bei-aelteren-Geforce-GPUs-frei-1558504/) (DE)
    [overclocking.com](https://overclocking.com/nv-uefi-unlocker-libere-puissance-ia-rtx-20-30-40/) (FR)
    [geekus.fr](https://geekus.fr/projets/nv-uefi-unlocker/) (FR)
    [LaRevueGeek](https://www.larevuegeek.com/articles/actualites-geforce-rtx-cet-outil-sur-cle-usb-debloque-certains-calculs-ia-sous-windows-article151918) (FR)
    [PCNews.ru](https://pcnews.ru/news/nv_uefi_unlocker_dla_windows_povysaet_ii_proizvoditelnost_rtx_20_rtx_30_i_rtx_40_do_75-1852242.html) (RU)
    [insidepc.tech](https://insidepc.tech/news/hardware-news/nv-uefi-unlocker-rtx-windows-tensor-unlock) (RU)
    [newgadget.club](https://newgadget.club/vidkrytyi-uefi-instrument-znimaie-polovynnyi-ai-limiter-na-gpu-nvidia-u-windows/) (UA)
    [streberi.rs](https://www.streberi.rs/nv-uefi-unlocker-do-75-vise-ai-performansi-na-rtx-20-30-40/) (SR)
    [Vmodtech](https://www.vmodtech.com/th/news/modder-nv-uefi-unlocker) (TH)
    [ChatNews.id](https://chatnews.id/nv-uefi-unlocker-gpu-nvidia) (ID)
    [KOCPC English](https://en.kocpc.com.tw/archives/26737) (EN)
  - **フォーラムとソーシャルプラットフォーム**: [Reddit](https://www.reddit.com/r/overclocking/comments/1xj5jp3/new_uefi_gpu_unlocking_tool_revealed_for_windows/) (EN)
    [WindowsForum](https://windowsforum.com/news/nv-uefi-unlocker-lifts-rtx-20-30-and-40-tensor-core-limits-ai-gains-and-secure-boot-risks.450453/) (EN)
    [eTeknix](https://www.eteknix.com/nv-uefi-unlocker-boosts-ai-performance-by-up-to-75-on-rtx-20-30-and-40-gpus/) (EN)
    [FreeLLM](https://freellm.vip/sites/nv-uefi-unlocker)(EN)
    [X/RoundtableSpace](https://x.com/RoundtableSpace/status/2115749232980140458) (EN)
    [X/Pirat_Nation](https://x.com/Pirat_Nation/status/2116303886604739008) (EN)
    [DNS Club](https://club.dns-shop.ru/amp/digest/187732-instrument-nv-uefi-unlocker-povyishaet-ii-proizvoditelnost-kart/) (RU)
    [Quasar Zone](https://quasarzone.com/bbs/qn_hardware/views/2085634) (KO)
    [GiggleHD](https://gigglehd.com/gg/hard/19358883) (KO)
    [Facebook/PCMR HUB](https://www.facebook.com/PCMRHUB/posts/nv-uefi-unlocker-is-an-open-source-uefi-level-pre-driver-tool-that-removes-nvidi/1546978424130406/) (EN)
    [Facebook/ComfyUI community](https://www.facebook.com/groups/comfyui/posts/1122947967144569/) (EN)
    [X/NFT_Chen](https://x.com/NFT_Chen/status/2116389085682241717) (ZH)
    [Instagram](https://www.instagram.com/p/DfKvpmvgUoO/) (ZH-HK)
    [X/xiax0603](https://x.com/xiax0603/status/2116550883018494257) (ZH)
    [Facebook/老N顯示卡](https://www.facebook.com/61579313407097/posts/122190692660977113/) (ZH-HK)
    [Facebook/Coolaler fans](https://www.facebook.com/coolalerfans/posts/1706720778130729/) (ZH-HK)
    [Facebook/Fier De Mon PC](https://www.facebook.com/FierDeMonPC/posts/1457447876541008/)(FR)
    [PCGH Extreme forum](https://extreme.pcgameshardware.de/threads/nv-uefi-unlocker-modder-schalten-zusaetzliche-ki-leistung-bei-aelteren-geforce-gpus-frei.679185/) (DE)
    [Hacker News](https://news.ycombinator.com/item?id=50272846) (EN)
    [Global Computer Community](https://globalcomputercommunity.com/index.php?/forums/topic/75-nv-uefi-unlocker-tensor-caps-lifted-in-windows-but-watch-the-board-power/)(EN)
    [Inven](https://www.inven.co.kr/board/party/6292/2046)(KO)
    [Bahamut forum "RTX 20/30/40 AI unlock compilation"](https://forum.gamer.com.tw/C.php?bsn=85831&snA=66) (ZH-TW, continuously updated thread)
    [Threads/so_budget_pc](https://www.threads.com/@so_budget_pc/post/DfRoUFpk_iA/) (ZH-TW)
    [Threads/PCDIY!](https://www.threads.com/@pc_market/post/DfPj-cQk4Kg/) (ZH-TW)
    [Threads/5min_ai](https://www.threads.com/@5min_ai/post/DfQgHJwmM9Q/) (ZH-TW, RTX 4060 laptop hands-on)
    [Instagram/PCDIY!](https://www.instagram.com/p/DfPj-eCE-HJ/) (ZH-TW)
    [Facebook/HKEPC](https://www.facebook.com/hkepc/posts/1573603334784893) (ZH-HK, 2080+ reactions)
    [Facebook/TangComputer](https://www.facebook.com/TangComputer/posts/1749128727213602) (ZH-TW)
    [Facebook/Vibe Coding Taiwan (3080 Ti hands-on)](https://www.facebook.com/groups/vibecodingtaiwan/posts/1102733862615084/) (ZH-TW)
    [X/hkepcmedia](https://x.com/hkepcmedia/status/2116590211350335552) (ZH-HK)
    [Reddit/r/DIY_Geeks](https://www.reddit.com/r/DIY_Geeks/comments/1xlbyh8/opensource_nv_uefi_unlocker_lifts_tensor_core/) (EN)
    [Reddit/r/NewMaxx](https://www.reddit.com/r/NewMaxx/comments/1xjratw/new_uefi_tool_lifts_nvidias_tensor_cap_on_rtx_20/) (EN)
    [Reddit/r/fosswire](https://www.reddit.com/r/fosswire/comments/1xl79do/opensource_nvuefiunlocker_tool_removes_nvidia/) (EN)
    [Reddit/r/Amd_Intel_Nvidia](https://www.reddit.com/r/Amd_Intel_Nvidia/comments/1xf014g/modders_unlock_hidden_ai_performance_on_nvidia/) (EN)
    [Reddit/r/LocalLLaMA "GPU unlocks (FP32 accumulation)"](https://www.reddit.com/r/LocalLLaMA/comments/1xgaapw/gpu_unlocks_fp32_accumulation_why_can_it_be/) (EN)
    [X/Pureinfotech](https://x.com/Pureinfotech/status/2117291128051700105) (EN)
    [X/qwerty__cs](https://x.com/qwerty__cs/status/2116136655719371131) (EN)
    [Instagram/ufd_tech](https://www.instagram.com/reel/De-ToVCgoRJ/) (EN, 120K+ likes)
    [Instagram/moddersinc](https://www.instagram.com/p/DfPiPqrG1CO/) (EN)
    [Instagram/code_signals](https://www.instagram.com/p/DfNV9ywFWPG/) (EN)
    [Instagram/classified.ai](https://www.instagram.com/reel/DfhO_Axgs2-/) (EN)
    [Guru3D forum thread](https://forums.guru3d.com/threads/modders-report-up-to-75-higher-ai-compute-on-geforce-rtx-20-30-and-40-cards.462390/) (EN)
    [Reddit/r/tomshardware](https://www.reddit.com/r/tomshardware/comments/1xl6s42/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/) (EN)
    [Reddit/r/HighVRAMHardwareWatch](https://www.reddit.com/r/HighVRAMHardwareWatch/comments/1xltzjg/opensource_usb_tool_unlocks_nvidias_halfspeed_gpu/) (EN)
    [Facebook/Tom's Hardware](https://www.facebook.com/tomshardware/posts/an-open-source-uefi-tool-nv-uefi-unlocker-lifts-nvidias-tensor-rate-cap-on-rtx-2/1542242557940157/) (EN)
    [Threads/@pzman3d](https://www.threads.com/@pzman3d/post/Df8zQyikyuj/) (ZH-TW)
  - **個人の実践記録と独立した書き起こし**: [Xiaoluobo blog "Unlocking FP16 compute on NVIDIA GPUs"](https://www.milobo.moe/2026/1966/) (ZH, personal practice write-up)
    [bailu974 "Secure Boot laptop practice record"](https://github.com/bailu974/nv-uefi-unlocker-on-SecureBoot) (ZH, stuck-key patch + Insyde per-file trust + ESP-resident deployment)
    [shisa84 "RTX 3060 unlocked vs RTX 5050: ComfyUI benchmark"](https://shisa84.github.io/rtx3060-unlocked-vs-rtx5050-comfyui/) (EN, v2.1.11 how-to + time/energy A/B across three workflows)
    [GitCode blog "Black screen or BSOD after unlock: full recovery & troubleshooting guide"](https://blog.gitcode.com/bf3d0aaaa2d69cfd458f5cdbf0942826.html) (ZH, troubleshooting-focused)
    [Bilibili "RTX 3080 Ti unlock — full walkthrough"](https://www.bilibili.com/opus/1266090375307591685) (ZH, viewer practice write-up)
    [GitCode blog "nv-uefi-unlocker community lineage and acknowledgements"](https://blog.gitcode.com/378fd52307292b3b145d70b50deba70b.html) (ZH)
    [CSDN blog "how to verify the unlock actually took effect"](https://blog.csdn.net/gitblog_00215/article/details/161440400) (ZH)

## Star History

<a href="https://www.star-history.com/?repos=physicsdolphin%2Fnv-uefi-unlocker&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=physicsdolphin/nv-uefi-unlocker&type=date&legend=top-left" />
 </picture>
</a>
