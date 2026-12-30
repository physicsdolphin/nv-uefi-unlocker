## Comment IC_kwDOVXjgVM8AAAAB6m2Rug — @relaynoir — 2026-12-30T16:51:46Z

URL: https://github.com/physicsdolphin/nv-uefi-unlocker/issues/455#issuecomment-8228016570

Ada OPT data point from #414 (AD104 4070 SUPER, GPC0.TPC0 OPT-layer): OPT_DIS immutable across four-state captures, DSOV 0x820084=1, resense-disable 0x821058=1, OVR[0]=1 probe left STATUS[0]=1. Maintainer archived it as fitting the AD104/GA10x resense boundary. So on Ada, OPT cuts currently have no software path; SS tensor unlock is the available win for all-OPT cards like this 2808. Full evidence zip in #414.

Evidence zip (loader.log, race stdout, four-state captures): https://github.com/physicsdolphin/nv-uefi-unlocker/issues/414#issuecomment-8227688695
