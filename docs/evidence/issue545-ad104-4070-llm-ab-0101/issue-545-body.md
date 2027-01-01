# RTX 4070 (AD104) before/after: no measurable LLM gain on an int8-heavy NVFP4 MoE (Basalt-Ada, Qwen4-35B-A3B)

First, thanks for the tool. It booted from USB, verified itself, and did exactly what the README says it does, with zero drama on my machine. I have been running local LLM inference on this card for a while and I wanted an honest A/B for the AI workload, so here is the data in case it is useful for the compatibility matrix or the FAQ.

## Machine

- RTX 4070 12 GB, AD104, 200 W power limit, driver 621.47, CUDA 13.5, Windows 11, 48 GB system RAM.
- Inference engine: Basalt-Ada (https://github.com/KurrynDev13/Basalt-Ada), v0.12.0-ada.3.
- Model: Qwen4-35B-A3B NVFP4, a sparse MoE (3B active). At 100K context the experts are placed 7.4 GiB VRAM / 9.4 GiB RAM, KV k8v4 is about 1 GiB, resident experts on, spec window 8, vision dynamic. Idle VRAM after load is about 11 GiB.

## Unlock state (ssdiag)

- `VERDICT [ada]: UNLOCKED (override values live)`, and it survived the driver handoff.
- Loader nv-uefi-unlocker v2.3.0-rc7, TX build, transaction complete, signed with my cert, booted from USB. Secure Boot was OFF on this path.
- Selectors written: SS0=0x88888888, SS1=0x8, Quadro override 0x823808 -> 0x03900888.
- Gates FEAT_PLM / XVE_PLM / RECONFIG_PLM = 0xffffffff, CANARY intact and SS live, selectors survive AON post-FLR.
- Topology the tool reports: AD104 is 5 GPC x 6 TPC x 2 SM = 60 SM; 23/30 TPC active = 46/60 SM; [PASS] TPC scan active=23/30, 1 TPC in RECONF. GPC0 is disabled by an actual fuse row (not recoverable by OVR), and the one RECONF TPC is the OVR race candidate.

## Method

- One server at a time, port 39461, killed at the end of each phase. Same flags for both phases: `serve` on `Qwen4-35B-A3B-Unbound-NVFP4.basalt` with max-context 102400, kv k8v4, vision dynamic, resident-experts, spec 8, ram-reserve-mib 0, fit-max-tokens.
- The two boots differ only in the unlock (plain boot vs. boot with the unlock verified active by ssdiag above). Same GPU clocks/power conditions on the card: the power limit stayed at 200 W both times.
- `bench_pack2.py` with a 100K-token book prompt, two scenes per phase: a ~100K-token summary (400 new tokens) and a ~100K-token needle (185 tokens), temperature 0.3, seed 42. Same script, same prompt, same seeds.
- Plus a short probe via `/v1/completions`, greedy, 128 tokens, ~200-token prompt, one prose item and one code item.
- `nvidia-smi` sampled every 0.5 s during the bench: power.draw, clocks.sm, memory.used.

## Results, before vs. after

| workload | before | after | delta |
| - | - | - | - |
| 100K summary, prefill | 4758 tok/s | 4804 tok/s | +1.0% |
| 100K summary, decode | 148 tok/s | 144 tok/s | -2.7% |
| 100K needle, prefill | 6476 tok/s | 6623 tok/s | +2.3% |
| 100K needle, decode | 150 tok/s | 147 tok/s | -2.0% |
| short probe, prose | 424 tok/s | 437 tok/s | +2.9% |
| short probe, code | 196 tok/s | 203 tok/s | +3.2% |

- Draft acceptance rates were identical in both phases: 58% / 67% / 97% / 78%. Output text was the same, and the needle answer was the same in both phases (the corpus ambiguity is a benchmark issue, not an engine one).
- Memory footprint was identical both phases: loaded 26.8 GiB, 9.7 GiB VRAM + 17.1 GiB RAM.
- Power and clocks: prefill 178 to 185 W before and 177 to 186 W after, decode 131 to 145 W before and 140 to 146 W after, against a 200 W board limit. SM clock ranged 2430 to 2745 MHz on both sides of the unlock, memory 10501 MHz, max SM clock reported by the card is 3105 MHz and it never reaches it.
- Sanity number after the unlock: cuBLAS FP32 SGEMM, N=4096, 21.50 TFLOP/s. That is about 74% of the Ada RTX 4070 FP32 CUDA-core peak, so the card is healthy and the unlock did not slow anything down.

## How I read this

- Prefill +1.7% on average and decode ~0, both inside the run-to-run noise of a single measurement each. No measurable gain on this workload.
- Decode is bandwidth bound: a 32 GiB sparse pack, roughly 2.3 GB read per token against 504 GB/s of GDDR6X bandwidth. The unlock raises issue rate, not bandwidth.
- Prefill on sm_89 in this MoE runs most of its hot paths on int8 tensor cores and dp4a, which the README explicitly lists as already full speed and out of scope of the gate. Only part of the prefill goes through FP8 E4M3 with FP16 accumulator, and that part is the one the unlock could affect, but its share is small.
- The card sits against the 200 W wall during prefill, so even the paths that are affected have no room to spend the extra issue rate. This is consistent with the repo FAQ note that int8/dp4a workloads are already full speed, and that the 1.5 to 2x typical figure only applies where the tensor rate is the wall.
- The gain reported in the README (prefill up to +19%, decode +5%) is a best case across cards and models. On a 4070 with an int8-heavy MoE engine at 100K context, the expectation should be near zero, and that is what I measured.

## One thing I did not try

The topology dump shows a 1 TPC RECONF candidate. There is the OVR race path to try to recover it, which would take the card from 46 to 48 SM, about +4.3% more SM. I did not run it. On this workload with the power wall at 200 W the expected end-to-end gain is close to nothing, and the README explicitly warns that this is the only remaining silicon headroom on Ada. It stays a future experiment, not a claim.

## Suggestion (small one)

If reports included the prefill gain percentage next to the GPU power limit of the test, it would be a lot easier to tell whether a number is expected or surprising. The 200 W wall on a 4070 explains this result in one line.

Thanks to the authors and everyone who contributed evidence for the Ada path. The tool is clean and well documented, and the FAQ already predicted this outcome correctly.
