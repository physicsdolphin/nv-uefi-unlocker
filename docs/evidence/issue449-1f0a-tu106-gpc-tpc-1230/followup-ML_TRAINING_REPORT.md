# End-to-end PyTorch training A/B on the unlocked GTX 1650 TU106 (10de:1f0a)

Follow-up to the hardware report in nv-uefi-unlocker#449 (v2.3.0-rc7, `10de:1f0a`, Gigabyte H310M S2H 2.0, Gentoo, driver 620.85.02 GSP, Secure Boot ON).

## Context

- **Hardware/unlock state** (same as #449): stock boot = 14 SM, 7 TPC, tensor path dead (HMMA ~0.8 TFLOPS, FP16 GEMM ~0.4 TFLOPS); unlocked boot = `gpc_unlock = all-off` + `tpc_unlock = all-off` → 36 SM, 18 TPC, 3/3 GPC, Tensor + RT arrays live.
- **Constraints unchanged between runs**: 90 W VBIOS power limit (default = max = 90 W), LACT V-F curve / +90 MHz core / +3000 MHz memory offsets active, 4 GB GDDR6 (128-bit).
- **No USB boot-loader change beyond #449**: the "before" run was made on a stock boot (no stick); the "after" run was made on the unlocked boot.

## Method

- **Model:** byte-level decoder-only Transformer, 3,017,475 parameters (RoPE, RMSNorm, SwiGLU hidden=704 with merged gate+up GEMM, GQA 4:2, QK-Norm, value residual, tied embeddings, no bias). Same code (`model.py`), same seed `1337`.
- **Data:** WikiText-103 raw, UTF-8 bytes (vocab 256). Batch 32 × block 256 = 8192 tokens/step; 6000 steps = 49.15M unique tokens (9.08% of train split, ~16.3 tokens/param), windows never repeated.
- **Optimizer:** AdamW fused, lr 1e-3, warmup 150, cosine to 1e-4, wd 0.01.
- **Stack:** PyTorch 2.14.1+cu126, CUDA 12.6, `torch.compile(mode="reduce-overhead", fullgraph=True, dynamic=False)`, `GradScaler` where AMP is used, master weights and AdamW state in FP32.
- **Precision selection:** `--precision auto` runs a microbenchmark of FP32/FP16/BF16 GEMM and picks the fastest dtype for the current card. It independently chose **float32 on the stock boot** (FP16 was slower) and **float16 AMP on the unlocked boot** (FP16 now faster).
- **Timing:** "steady" = per-step compute only (no compile, validation, logging, generation); "total wall" = script start to checkpoint + sample generation. Validation every 500 steps on 32 fixed batches.
- **Reproduce:** see `outputs/` logs / JSON in the gist; commands:

```bash
cd /home/akula/Projects/mini-transformer-train
.venv/bin/python prepare_data.py
.venv/bin/python train.py --steps 6000 --batch-size 32 --block-size 256 \
    --n-layer 4 --n-head 4 --n-kv-head 2 --n-embd 256 --ffn-hidden 704 \
    --precision auto --compile-mode reduce-overhead --tag final_fp16
```

## 1. Controls at matched precision (isolates the unlock)

Same model, batch and harness; only the boot state differs (stock 14 SM vs unlocked 36 SM):

| Mode | Stock 14 SM | Unlocked 36 SM | Ratio |
|---|---:|---:|---:|
| eager FP32, ms/step | 139.71 | 91.39 | 1.53× |
| compile_reduce FP32, ms/step | 105.57 (bench) / 107.09 (full run) | 64.94 | ~1.65× |
| compile_reduce FP32, tokens/s | 76,499 | 126,148 | 1.65× |
| eager FP16, ms/step | 461.15 | 53.78 | 8.6× |

FP16 on the stock boot was **3.3× slower than FP32** (461.15 vs 139.71 ms/step) — the tensor path was effectively dead. After the unlock, FP16 is 2.5× faster than FP32 at `compile_reduce` (25.55 vs 64.94 ms/step; final full run 25.21) and 1.7× faster even eager.

## 2. Full 6000-step training runs

"Before" = stock boot, FP32, `compile_reduce`; "after" = unlocked boot, FP16 AMP + GradScaler, `compile_reduce`. Same model/seed/data budget.

| Metric | Before (FP32, 14 SM) | After (FP16 AMP, 36 SM) | Change |
|---|---:|---:|---:|
| GPU state | 14 SM, tensor dead | 36 SM, tensor live (`sm_count=36` in JSON) | — |
| Precision | float32, autocast off | float16 autocast + GradScaler (init 4096), FP32 master weights | — |
| Compile + first step | 2.706 s | 2.773 s | — |
| Steady compute (6000 steps) | 642.410 s | **151.252 s** | ×4.25 |
| Mean step time (steady) | 107.086 ms | **25.213 ms** | ×4.25 |
| Throughput (steady) | 76,499 tok/s | **324,914 tok/s** | ×4.25 |
| Train wall (incl. compile + eval) | 658.116 s | **157.499 s** | ×4.18 |
| Total wall (everything) | 663.181 s (11:03) | **161.958 s (2:42)** | **×4.09** |
| Peak VRAM (allocated) | 685.3 MiB | **399.7 MiB** | −41.7% |
| `val_loss` (nats/byte) | 1.16583 | 1.16709 | +0.00126 (+0.11%) |
| `val_bpb` (bits/byte) | 1.68193 | 1.68375 | +0.00182 (+0.11%) |
| `val_ppl` per byte | 3.2086 | 3.2126 | +0.13% |

**Decomposition (do not conflate):** the ×4.09 end-to-end number combines the hardware unlock (14→36 SM, tensor path enabled; same-precision FP32 control ~1.6×) **and** switching FP32→FP16 AMP (which was impossible/useless before the unlock: FP16 was 3.3× slower on stock, and `--precision auto` correctly fell back to FP32 there).

## 3. Quality / convergence

- `val_loss` difference +0.00126 nats/byte (+0.11%) on one seed at 49.15M tokens — within numerical noise; FP32 master weights + AdamW state, GradScaler protects against underflow.
- Smoke test (100 steps): FP32 loss 2.2845 / val 2.1590; FP16 loss 2.2849 / val 2.1607.
- Checkpoint after reboot re-evaluates to `val_loss=1.16709` (FP32 eval) / `1.16708` (FP16 eval).
- No pruning/quantization/distillation/gradient checkpointing; `torch.compile`, CUDA graphs, fused AdamW and the merged gate+up GEMM change only how the same operations execute.

## Limitations

- One seed (`1337`), one model size, one corpus; no multi-seed error bars.
- The "before" run's JSON predates the `sm_count` logging field (it records `compute_capability: 7.5`; the boot was the stock 14-SM boot and `--precision auto` chose float32). The "after" run records `sm_count: 36`.
- VRAM peaks are taken from the full-run metrics (`final_metrics.json` / `final_fp16_metrics.json`); sweep-table VRAM numbers use a different measurement point and are not directly comparable.
- Not a maintained benchmark — a side project's before/after report from the same machine as #449.

## Files

- `final_metrics.json`, `final_fp16_metrics.json` — full run metrics.
- `train_final.log`, `train_final_fp16.log` — full run logs.
- `benchmark_final_model.json` — stock-boot microbenchmarks (eager FP32/FP16/BF16, compile_reduce FP32).
- `sweep_v2_summary.md`, `sweep_v2_core.json`, `sweep_v2_top_b32.json` — unlocked-boot sweep (FP32/FP16 controls, compile modes).
- `REPORT_BEFORE_AFTER.md` — original Russian report (contains the "TU117" typo; corrected in this document).
