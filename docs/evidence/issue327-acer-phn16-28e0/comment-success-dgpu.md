补测独显直连(NVIDIA GPU Only):使用 v2.2.1,正常进入 Windows 11,不再卡在 Acer logo。

ssdiag(管理员):VERDICT [ada]: UNLOCKED (override values live),与混合模式一致。完整输出见附件 ssdiag_v2.2.1_dgpu.txt。
之前左侧约 1/3 的大面积花屏已消失。但启动阶段(Windows 11 圆圈动画出现时),屏幕最左侧上部仍有两行小色块:一行黄色、一行绿色,每行约 8 个矩形块,每块约 2-4 个字符宽;随圆圈动画同时出现和消失,进入桌面后正常。
至此混合与独显直连两种模式均验证通过。

[loader.dgpu.log.txt](https://github.com/user-attachments/files/36258168/loader.dgpu.log.txt)
[ssdiag_v2.2.1_dgpu.txt](https://github.com/user-attachments/files/36258231/ssdiag_v2.2.1_dgpu.txt)
