# Cyberpunk 2077 built-in benchmark — GTX 1650 TU106 (10de:1f0a), stock 14 SM vs unlocked 36 SM

- Machine: Gigabyte H310M S2H 2.0, i5-9400F, Gentoo, NVIDIA 620.85.02 (GSP), Secure Boot ON
- Unlock: nv-uefi-unlocker v2.3.0-rc7, `gpc_unlock=all-off` + `tpc_unlock=all-off` (USB stick boot), 7->18 TPC / 14->36 SM
- Game: Cyberpunk 2077 GOG 2.51, Proton-CachyOS Latest-x86_64_v3 (cachyos-11.0), Heroic sideload, UMU, GameMode; env PROTON_ENABLE_NVAPI=1, VKD3D_CONFIG=dxr
- Settings (UserSettings.json): 1920x1080 BorderlessWindowed, VSync off, TextureQuality Medium, shadows/fog/clouds/SSR/AO Medium, MotionBlur Off, RT Lighting Medium (other RT options off), ResolutionScaling Off for #1, DLSS Balanced for #2-#5, CNN=Legacy (#2-#3) / Transformer2 (#4-#5)
- Power: VBIOS 90 W limit; LACT V-F curve active in both boots
- Logs: MangoHud CSV in ~/mangohud/ ; metrics from CSV over exact in-game benchmark windows (time-weighted via frametime, 1% low = slowest 1% frames)

| # | Mode | Stock avg FPS | Unlocked avg FPS | Ratio | Stock 1% low | Unlocked 1% low | Stock W | Unlocked W | Stock MHz | Unlocked MHz | VRAM stock -> unlocked (GiB) |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | DLSS off, RT off | 42.53 | 58.63 | x1.38 | 22.6 | 26.4 | 86.4 | 86.8 | 1922 | 1706 | 3.27 -> 3.23 |
| 2 | DLSS Balanced + CNN, RT off | 44.73 | 84.06 | x1.88 | 34.6 | 36.3 | 70.5 | 87.2 | 1935 | 1766 | 3.21 -> 3.15 |
| 3 | DLSS Balanced + CNN, RT Medium | 18.04 | 32.44 | x1.80 | 6.6 | 9.2 | 76.2 | 85.0 | 1932 | 1691 | 3.97 -> 3.96 |
| 4 | DLSS Balanced + Transformer2, RT off | 20.09 | 70.61 | x3.51 | 9.1 | 35.8 | 58.9 | 86.7 | 1935 | 1756 | 3.91 -> 3.80 |
| 5 | DLSS Balanced + Transformer2, RT Medium | 11.95 | 32.38 | x2.71 | 4.9 | 13.1 | 66.7 | 85.5 | 1935 | 1667 | 3.96 -> 3.98 |

Key observations:
- DLSS alone on stock gives only +5% (42.5->44.7 avg) with GPU power dropping 86->70 W - limited by CPU/benchmark ceiling (~45 fps); on unlocked it gives +43% (58.6->84.1) and +88% vs stock DLSS.
- Transformer2 is catastrophically slow on stock (20.1 fps RT off, 11.95 with RT; 58.9 W, tensor path dead) but x3.51 faster on unlocked (70.6 fps); on unlocked CNN vs T2 gap is only 84.1->70.6 (-16%).
- RT Medium pushes VRAM to 3.96-4.00 GiB (4 GB card) in both states; unlocked still x1.80 / x2.71.
- At 36 SM the card hits the 90 W VBIOS cap and clocks drop ~9-12% (1706-1766 vs 1922-1935 MHz).

CSV files (stock -> unlocked):
1: Cyberpunk2077_2026-12-30_23-59-14.csv [136.0-215.5 s] -> Cyberpunk2077_2026-12-31_00-25-06.csv [114.0-192.5 s]
2: Cyberpunk2077_2026-12-31_00-06-08.csv [0.0-63.9 s] -> Cyberpunk2077_2026-12-31_00-29-41.csv [14.0-88.5 s]
3: Cyberpunk2077_2026-12-31_00-09-37.csv [0.0-68.5 s] -> Cyberpunk2077_2026-12-31_00-31-53.csv [33.0-112.5 s]
4: Cyberpunk2077_2026-12-31_00-13-58.csv [19.0-100.5 s] -> Cyberpunk2077_2026-12-31_00-35-14.csv [3.0-77.5 s]
5: Cyberpunk2077_2026-12-31_00-17-20.csv [10.0-115.5 s] -> Cyberpunk2077_2026-12-31_00-38-05.csv [0.0-65.1 s]

## In-game benchmark result screens (complete, 10 runs)

Photos: `~/Документы/1,2,3,4,5,6,7,8,9,10` (1/2/6/7 are AVIF screenshots; 3/4/5/8/9/10 are JPG photos). All show: GTX 1650 4064 MB, NVIDIA 62085 [62115_cachyos-11.0-20261204-slr+], i5-9400F, 15937 MB RAM, "Windows 11 Pro" (Proton prefix), 1920x1080 borderless, textures Medium, VSync off.

| # | Mode | Stock Avg | Stock Min | Stock Max | Unlocked Avg | Unlocked Min | Unlocked Max | Avg ratio |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | DLSS off, RT off | 42.76 | 35.08 | 51.39 | 59.28 | 48.54 | 72.13 | x1.39 |
| 2 | DLSS Balanced + CNN, RT off | 44.72 | 37.87 | 52.26 | 85.51 | 67.71 | 109.10 | x1.91 |
| 3 | DLSS Balanced + CNN, RT Medium | 18.04 | 13.36 | 24.60 | 32.39 | 22.57 | 43.71 | x1.80 |
| 4 | DLSS Balanced + Transformer2, RT off | 20.19 | 18.43 | 21.84 | 71.39 | 58.61 | 88.11 | x3.54 |
| 5 | DLSS Balanced + Transformer2, RT Medium | 11.87 | 9.89 | 14.28 | 32.41 | 26.98 | 41.01 | x2.73 |

Cross-check with MangoHud CSV averages (time-weighted over benchmark windows): 42.53/44.73/18.04/20.09/11.95 stock and 58.63/84.06/32.44/70.61/32.38 unlocked - agreement within ~1-2% (CSV windows include a bit of the result-screen background time).
