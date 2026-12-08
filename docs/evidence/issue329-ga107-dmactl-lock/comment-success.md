**SUCCESS — Official v2.2.1 confirmed on bare-metal GA107!**

Your fix worked beautifully on my Yeston RTX 3050 6GB (10DE:2584), Dell OptiPlex 5060, Q370, Intel i5-8500, Windows 11 Pro.

Both Falcon resets completed successfully, FWSEC passed, WPR2 was verified, and the unlocked selectors survived PCIe FLR and Windows driver initialization.

Matched stock versus unlocked benchmark results:

- FP16: 14.25 → 23.61 TFLOPS (+65.7%)
- BF16: 13.13 → 24.52 TFLOPS (+86.7%)
- TF32: 6.08 → 11.80 TFLOPS (+94.0%)
- INT8: 11.11 → 13.66 TOPS (+23.0%, attributed to sustained clock differences)

All numerical accuracy tests passed with identical results to stock.

No overclocking, driver changes, VBIOS modifications or power limit increases. Maximum sampled power was 69.53 W.

The SEC2 scrubber timed out nonfatally, but the transaction continued successfully.

The official v2.2.1 release was used without modification. Full loader log and benchmark evidence have been preserved.

Thank you very much for investigating our original report and releasing the fix so quickly. This is a significant improvement for those of us running local AI video generation on these smaller GPUs.
