**GA107 Secure Boot and BitLocker — Reproduction Package**

As promised, we have prepared a complete reproduction package for our successful v2.2.1 GPU unlock while retaining Secure Boot and BitLocker protection.

The attached ZIP includes:

- Microsoft-signed shim and MokManager boot files.
- Our GOP-visible confirmation source patch.
- Reproducible loader build and signing instructions.
- Individual MOK certificate generation and enrollment instructions.
- Complete USB directory layout.
- NVIDIA firmware asset acquisition instructions.
- Windows chainloading instructions.
- Recovery and rollback procedures.
- Sanitized successful loader log.
- Paired benchmark results.
- SHA-256 checksums, licenses and attribution.

Our verified performance improvements:

- FP16: +55.7%
- BF16: +60.5%
- TF32: +59.9%

Secure Boot remained enabled, BitLocker remained fully encrypted and protected, and all benchmark accuracy checks passed.

The package has been audited for sensitive information and redistribution restrictions. Users generate their own signing certificate and acquire the required NVIDIA firmware assets separately.

The signed USB boot method is verified on our Dell OptiPlex 5060 with a Yeston RTX 3050 6GB.

We are now working on automatic internal startup without requiring the USB stick.

Hopefully, this package saves other users considerable time and helps with future official releases.

Thank you again for your excellent work on v2.2.1.[](url)

[GitHub-Release-GA107-v2.2.1-SecureBoot.zip](https://github.com/user-attachments/files/36009396/GitHub-Release-GA107-v2.2.1-SecureBoot.zip)
