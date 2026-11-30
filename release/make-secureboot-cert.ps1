#requires -Version 5.1
<#
.SYNOPSIS
  Per-machine Secure Boot self-sign kit for nv-uefi-unlocker (route A). GPL-2.0.

.DESCRIPTION
  Generates ONE code-signing certificate for THIS machine (RSA3072, 10 years,
  CN=NVUU-SB-<hostname>-<date>), exports the DER .cer for BIOS db enrollment,
  optionally signs a BOOTX64.EFI with signtool in the same step, and prints the
  enrollment walkthrough.

  Trust model: per-machine. The .cer you enroll trusts exactly the binaries
  signed with THIS certificate - keep the .pfx/.key private, never reuse across
  machines, and re-sign on every loader update (the signature covers bytes;
  assets/*.bin are not PE-verified and need no signing).

  Windows-native: PowerShell 5.1 + signtool (Windows SDK). No WSL needed.

.PARAMETER OutDir
  Output directory for the .cer/.pfx (default: current directory).

.PARAMETER SignPath
  Optional path to a BOOTX64.EFI to sign with the new certificate.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\make-secureboot-cert.ps1 -OutDir . -SignPath E:\BOOTX64.EFI
#>
param(
  [string]$OutDir = ".",
  [string]$SignPath = "",
  [string]$Subject = "NVUU-SB"
)
$ErrorActionPreference = "Stop"
$hn = ($env:COMPUTERNAME -replace '[^A-Za-z0-9_-]', '')
$stamp = Get-Date -Format 'yyyyMMdd'
$cn = "$Subject-$hn-$stamp"

Write-Host "[1/4] generating per-machine code-signing cert (RSA3072, 10y): CN=$cn"
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=$cn" `
  -KeyAlgorithm RSA -KeyLength 3072 -KeyExportPolicy Exportable `
  -CertStoreLocation 'Cert:\CurrentUser\My' -NotAfter (Get-Date).AddYears(10)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "[2/4] exporting DER certificate for BIOS db enrollment"
$cerPath = Join-Path $OutDir "$cn.cer"
Export-Certificate -Cert $cert -FilePath $cerPath -Type CERT | Out-Null

# Random printable PFX password, printed once at the end.
$chars = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789'.ToCharArray()
$pwPlain = -join (1..20 | ForEach-Object { $chars | Get-Random })
$pw = ConvertTo-SecureString -String $pwPlain -AsPlainText -Force
$pfxPath = Join-Path $OutDir "$cn.pfx"
Export-PfxCertificate -Cert $cert -FilePath $pfxPath -Password $pw | Out-Null

$signtool = $null
try { $signtool = (Get-Command signtool.exe -ErrorAction Stop).Source } catch {}
if (-not $signtool) {
  $kits = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin' -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending
  foreach ($d in $kits) {
    foreach ($arch in @('x64', 'x86')) {
      $p = Join-Path $d.FullName "$arch\signtool.exe"
      if (Test-Path $p) { $signtool = $p; break }
    }
    if ($signtool) { break }
  }
}

if ($SignPath) {
  Write-Host "[3/4] signing $SignPath"
  if ($signtool) {
    & $signtool sign /fd SHA256 /p $pwPlain /f $pfxPath $SignPath
    $sig = Get-AuthenticodeSignature $SignPath
    Write-Host ("      signature present: signer='{0}' status={1}" -f $sig.SignerCertificate.Subject, $sig.Status)
    Write-Host "      note: Status may read NotTrusted/UnknownError here - expected. Windows does not trust a self-enrolled CA by default; the FIRMWARE trusts this cert via the db you enroll below."
  } else {
    Write-Host "[3/4] signtool.exe not found - sign manually with the password printed below:"
    Write-Host "      signtool sign /fd SHA256 /p <PFX password> /f `"$pfxPath`" `"$SignPath`""
  }
} else {
  Write-Host "[3/4] no -SignPath given - sign later:"
  Write-Host "      signtool sign /fd SHA256 /p <PFX password> /f `"$pfxPath`" <BOOTX64.EFI>"
}

Write-Host "[4/4] done. PFX password: $pwPlain"
Write-Host ""
Write-Host "BIOS db enrollment (route A - APPEND only, never delete factory keys):"
Write-Host "  1. Suspend BitLocker first (PCR7 changes): Suspend-BitLocker -RebootCount 1"
Write-Host "  2. Copy $cerPath onto the FAT32 USB stick (or any FAT32 volume)."
Write-Host "  3. BIOS -> Security -> Secure Boot -> Key Management -> Authorized Signatures (db) -> Append."
Write-Host "  4. Select the .cer from the USB volume, save (F10), reboot."
Write-Host ""
Write-Host "Trust model: per-machine - this cert trusts only binaries signed with this key."
Write-Host "Keep $pfxPath private (deleting it after signing is fine); never reuse across machines."
Write-Host "sbat note: rc6+ builds carry an .sbat section; your own CA in db is unaffected unless an"
Write-Host "OEM dbx/sbat rule names it."
