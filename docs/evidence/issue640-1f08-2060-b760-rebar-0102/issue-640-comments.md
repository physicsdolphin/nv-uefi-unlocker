## Comment 1 — Azhares44 @ 2027-01-02T02:07:16Z
来源：https://github.com/physicsdolphin/nv-uefi-unlocker/issues/640#issuecomment-8296421623

## Update: SUCCESS with v2.3.0-rc8!

I can confirm that the new `config` route resolves the boot hang on my ASUS RTX 2060 TU106 and ASUS PRIME B760-PLUS D4.

### Working configuration

- CUDA cores: 2304
- Resizable BAR: Enabled
- BAR1: 8192 MiB
- Secure Boot: Enabled
- Windows boot: Successful

### Working tx.ini

    tpc_unlock = all-off
    rebar = auto
    rebar_route = config
    rebar_realloc = best-effort
    rebar_then_tx = true

Initial stability tests and benchmarks completed successfully, with no errors observed. Long-term stability remains to be tested.

Both TPC unlock and Resizable BAR are now working simultaneously.

Successful boot logs are attached.

Thank you very much for the rc8 update and your excellent work on this project!

<img width="384" height="534" alt="image" src="https://github.com/user-attachments/assets/4ae83311-fe7b-44fc-8815-b30e7d11a00e" />

[loader-rc8-combined-success.log](https://github.com/user-attachments/files/37092129/loader-rc8-combined-success.log)
[loader-rc8-rebar-success.log](https://github.com/user-attachments/files/37092130/loader-rc8-rebar-success.log)


## Additional finding: ReBAR performance regression in Steel Nomad Light 3DMARK

Although rc8 successfully enables Resizable BAR alongside TPC unlock, I observed a significant performance regression in Steel Nomad Light (DX12) 3DMARK.

### Test conditions

- GPU: ASUS RTX 2060 TU106, 2304 CUDA cores
- Tool version: v2.3.0-rc8
- ReBAR route: config
- Identical GPU and VRAM overclocking
- Identical power limit and dual-monitor configuration
- Two benchmark runs per configuration

### Results

| ReBAR | Run 1 | Run 2 | Average |
|---|---:|---:|---:|
| Enabled | 7153 | 7185 | 7169 |
| Disabled | 8469 | 8515 | 8492 |

Enabling ReBAR results in approximately 15.58% lower performance in Steel Nomad Light.

Disabling ReBAR restores performance, with an improvement of approximately 18.45%.

Interestingly, Time Spy 3DMARK showed almost no performance difference with ReBAR enabled.

No crashes or graphical artifacts were observed during these benchmarks.

The exact cause of this regression remains unknown, and gaming performance has not yet been evaluated.

I am sharing these findings in case they are useful for further investigation of the new ReBAR implementation.

Thanks again for your excellent work! 