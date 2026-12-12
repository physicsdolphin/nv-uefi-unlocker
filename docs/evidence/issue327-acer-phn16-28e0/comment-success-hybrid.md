已测试 v2.2.1(BOOTX64.EFI.2.2.1):沿用现有的 2.2.0 资产集,只替换 EFI/BOOT/BOOTX64.EFI,未放任何 marker。

混合模式(Automatic):正常进入 Windows 11,不再卡在 Acer logo。
系统内以管理员身份运行 ssdiag:VERDICT [ada]: UNLOCKED (override values live)。完整输出见附件 ssdiag_v2.2.1_hybrid.txt;loader.log 见附件 loader.log.txt。
独显直连(NVIDIA GPU Only):尚未测试。稍后会补测,并反馈左侧约 1/3 花屏是否消失,同时附上该模式下的 ssdiag 输出。
因此这台 Acer PHN16-72(RPL EQE_RTX,Insyde BIOS V1.16)应该就是 #242 中 \usbroot 回退重试导致挂死的又一个确认案例,v2.2.1 已修复。感谢作者!

[ssdiag_v2.2.1_hybrid.txt](https://github.com/user-attachments/files/36257874/ssdiag_v2.2.1_hybrid.txt)

[loader.log.txt](https://github.com/user-attachments/files/36257918/loader.log.txt)
