### 建议类型 / Request type

功能改进 / Feature improvement

### 当前问题与需求 / Current problem and need

Hi! First, thanks for your work on nv-uefi-unlocker and SSDiag, the diagnostic capabilities are particularly interesting cause i'm investigating TPC/SM floorsweeping on a consumer Ampere GPU and would like to ask whether GA10X-specific diagnostics could be supported by SSDiag.

Example: RTX 3070 exposes 46 SMs (23 TPCs) while the full GA104 configuration has 48 SMs (24 TPCs).

I'm interested in understanding whether the missing TPC is:
Disabled through an OPT/floorsweeping configuration.
Marked as defective through the corresponding DEFECT fields.
Excluded through a different hardware or firmware configuration.
**I noticed that SSDiag already includes several TPC-related fuse reads, such as TPC_OPT, TPC_DEFECT and CTRL_OPT. However, the current diagnostic output appears to group these reads under an Ada-specific section.**

My questions:
Are these register definitions and bitfields also valid for GA104, or are they specific to Ada?
Is there an established GA10x register mapping for OPT_TPC_DISABLE, TPC_DEFECT, TPC_STATUS and the associated reconfiguration/override fields?
Would it be possible to extend SSDiag with read-only TPC floorsweep reporting for GA102/GA104?
Are there any existing tools or documented methods that can distinguish defective TPCs from software-disabled TPCs on consumer Ampere GPUs?


**Thanks for your time and for maintaining this project!**

### 期望改进 / Desired improvement

I'm not requesting an SM unlock implementation at this stage. The initial goal is strictly diagnostic to identify the actual TPC configuration and determine whether the missing TPC is defective or merely disabled.

### 相关版本、文档与参考资料 / Versions, documentation and references

_No response_

### 替代方案与补充信息 / Alternatives and additional context

_No response_
