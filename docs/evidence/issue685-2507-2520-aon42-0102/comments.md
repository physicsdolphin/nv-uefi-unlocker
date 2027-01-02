## Comment by `watkarullezzz` (2027-01-02T09:54:50Z)

Attaching the sanitized EFI `loader.log` from the 42-write `aon-all` (`0xeac06958`) multi-GPU boot (only the Windows ESP partition GUID and USB MBR signature were redacted; all transaction, PLM, FLR, and handoff lines are untouched).

Also verified end-to-end stability under multi-GPU LLM inference (Ollama `llamacpp` CUDA 12, `100% GPU` split across `2520` + `2507`, `num_ctx=4096`, ~2,400-token prompt, `temperature=0`, 2 runs):
- **`qwen2.5vl:7b`** (5.5 GB, `4.8 GB` on `2520` + `3.0 GB` on `2507`): **prefill `2400–2681 tok/s`** (~0.90 s for 2,405 tok), **decode `44.7 tok/s`**
- **`qwen3:14b`** (9.6 GB, `4.85 GB` on `2520` + `5.63 GB` on `2507`): **prefill `1191–1306 tok/s`** (~1.84 s for 2,402 tok), **decode `23.3 tok/s`**

Zero errors, zero TDRs, both cards remain `UNLOCKED` (`CANARY: intact`).

[loader-aon42-clean.log](https://github.com/user-attachments/files/37098478/loader-aon42-clean.log)
