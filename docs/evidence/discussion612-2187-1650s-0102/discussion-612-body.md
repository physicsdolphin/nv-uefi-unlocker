Hi! Reporting a successful field unlock on an ASUS GeForce GTX 1650 SUPER (TU116-A1) using v2.3.0-rc7 under Windows 11.

#### System & Build Details
* GPU: ASUS GeForce GTX 1650 SUPER 4GB (VBIOS 90.16.46.00.47)
* Motherboard: Asus Rog Strix B550 Gaming F
* OS: Windows 11 64-bit
* Driver:621.47
* GSP Mode: Enabled
* Secure Boot: Disabled

#### Configuration (tx.ini)
gpc_unlock = all-off
tpc_unlock = all-off

#### Results
* v2.2.1 (earlier test): UEFI transaction completed (`tu10x:unlock=true`), but Windows hard-froze right before the login screen (even with an empty `tx.ini`).
* v2.3.0-rc7: Boots cleanly into Windows 11 with zero issues.
* Unlocked Specs (verified in GPU-Z 2.72.0):
  * Shaders: 1280 -> 1408 Unified
  * TMUs: 80 -> 88
  * Texture Fillrate: 143.7 GTexel/s -> 156.0 GTexel/s
* Stability: Passed 3DMark Time Spy, Furmark2 and Unigine Heaven cleanly.

*(Note: Also tested `rebar = 11/9`, `10/9`, and `9` on this AM4 board with Above 4G Decoding enabled—those caused a black screen / BIOS fallback)

Some rapid benchs (locked/unlocked):
Furmark2: 3503 -> 3424
Unigine Heaven: 3105 -> 3224
3d mark time spy: 5049 -> 5266

[loader.log](https://github.com/user-attachments/files/37087428/loader.log)

<img width="388" height="539" alt="Capture d&#39;écran 2027-01-01 213046" src="https://github.com/user-attachments/assets/8f8d66c8-781c-444e-b0aa-5c8ebbf6d9f0" />

https://www.techpowerup.com/gpuz/details/5u849