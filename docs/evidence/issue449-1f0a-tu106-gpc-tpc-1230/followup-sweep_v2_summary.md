# Сводка перебора оптимизаций (sweep v2)

- GPU: NVIDIA GeForce GTX 1650
- PyTorch: 2.14.1+cu126, CUDA: 12.6, SM: 36
- Все замеры: steady-state участок без компиляции; разные конфиги — разные числа шагов прогрева/замера.

## Batch 32, block 256 (основной режим, 8192 токена/шаг)

| Режим | мс/шаг | Токенов/с | Прогрев, с | Шагов замера | Пик VRAM, МиБ | Источник |
|---|---:|---:|---:|---:|---:|---|
| compile_max_autotune_no_cg_fp16 | 24.92 | 328,704 | 14.21 | 200 | 405.8 | sweep_v2_top_b32.json |
| compile_max_autotune_fp16_forced | 25.23 | 324,706 | 450.84 | 15 | 38.9 | sweep_v2_heavy.json |
| compile_reduce_fp16_cublaslt | 25.34 | 323,338 | 0.86 | 40 | 38.9 | sweep_v2_variants.json |
| compile_max_autotune_fp16 | 25.38 | 322,796 | 1.71 | 200 | 38.9 | sweep_v2_top_b32.json |
| compile_reduce_fp16 | 25.55 | 320,645 | 0.93 | 200 | 38.9 | sweep_v2_top_b32.json |
| compile_default_fp16 | 25.65 | 319,381 | 2.55 | 200 | 405.8 | sweep_v2_top_b32.json |
| compile_reduce_fp16_pad | 25.85 | 316,922 | 2.48 | 40 | 38.9 | sweep_v2_pad.json |
| compile_reduce_fp16_adamw_foreach | 26.16 | 313,128 | 0.90 | 40 | 47.2 | sweep_v2_variants.json |
| eager_fp16 | 53.78 | 152,329 | 0.51 | 40 | 482.5 | sweep_v2_core.json |
| eager_fp16_cublaslt | 53.95 | 151,835 | 0.63 | 200 | 482.2 | sweep_v2_top_b32.json |
| compile_max_autotune_fp32_forced | 64.79 | 126,430 | 381.79 | 15 | 42.9 | sweep_v2_heavy.json |
| compile_default_fp32 | 64.83 | 126,358 | 14.67 | 40 | 689.4 | sweep_v2_core.json |
| compile_reduce_fp32 | 64.94 | 126,148 | 8.64 | 40 | 42.9 | sweep_v2_core.json |
| compile_max_autotune_no_cg_fp32 | 65.26 | 125,522 | 21.39 | 40 | 714.9 | sweep_v2_core.json |
| compile_reduce_fp32_adamw_foreach | 66.22 | 123,707 | 1.09 | 40 | 47.2 | sweep_v2_variants.json |
| compile_reduce_fp32_cublaslt | 68.30 | 119,933 | 2.64 | 40 | 42.9 | sweep_v2_variants.json |
| compile_max_autotune_fp32 | 68.90 | 118,893 | 37.40 | 40 | 55.7 | sweep_v2_core.json |
| compile_reduce_fp32_pad | 69.86 | 117,257 | 1.14 | 40 | 42.9 | sweep_v2_pad.json |
| eager_fp32 | 91.39 | 89,633 | 0.88 | 40 | 761.6 | sweep_v2_core.json |
| eager_fp32_cublaslt | 91.80 | 89,233 | 0.85 | 40 | 761.6 | sweep_v2_variants.json |
| compile_max_autotune_bf16 | 110.24 | 74,311 | 13.27 | 40 | 679.3 | sweep_v2_variants.json |
| compile_reduce_bf16 | 110.27 | 74,290 | 10.61 | 40 | 680.2 | sweep_v2_variants.json |
| eager_bf16 | 116.70 | 70,195 | 0.95 | 40 | 679.7 | sweep_v2_core.json |

## Другие размеры batch

| Режим | Batch | мс/шаг | Токенов/с | Прогрев, с | Шагов замера | Источник |
|---|---:|---:|---:|---:|---:|---|
| compile_max_autotune_no_cg_fp16 | 64 | 51.72 | 316,765 | 43.08 | 80 | sweep_v2_top_b64.json |
| compile_reduce_fp16 | 64 | 54.81 | 298,927 | 14.21 | 80 | sweep_v2_top_b64.json |

## Ошибки во время перебора (включая исправленные и перезапущенные)

| Режим | Batch | Ошибка | Источник |
|---|---:|---|---|
| compile_reduce_bf16 | 32 | FailOnRecompileLimitHit: Hard failure due to fullgraph=True | sweep_v2_core.json |
| compile_max_autotune_bf16 | 32 | FailOnRecompileLimitHit: Hard failure due to fullgraph=True | sweep_v2_core.json |
| compile_reduce_fp16_pad | 32 | RuntimeError: Either mode or options can be specified, but both can't be specified at the same time. | sweep_v2_variants.json |
| compile_reduce_fp32_pad | 32 | RuntimeError: Either mode or options can be specified, but both can't be specified at the same time. | sweep_v2_variants.json |
