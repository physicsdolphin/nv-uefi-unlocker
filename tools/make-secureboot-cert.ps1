#requires -Version 5.1
<#
.SYNOPSIS
  Per-machine Secure Boot signing kit for nv-uefi-unlocker (Route A/B/AB). GPL-2.0.

.DESCRIPTION
  Route A: generate ONE code-signing certificate for THIS machine (RSA3072,
  10 years, CN=NVUU-SB-<hostname>-<date>), export the DER .cer for firmware db
  enrollment, optionally sign a copy of BOOTX64.EFI with signtool, and print
  the walkthrough.

  Route B: generate the same kind of per-machine MOK certificate, add the
  .sbat section that shim >= 15.3 requires, sign the second-stage loader as
  grubx64.efi, optionally fetch shim/mmx64 from the distribution, and stage the
  four-file EFI/BOOT layout. -HashEnroll skips the key and signature and leaves
  the patched loader for MokManager's "Enroll hash from disk".

  Route A+B: both artifact sets from the same certificate. A stays at OutDir;
  B goes to <OutDir>\route-b\.

  Windows tooling: Route A is fully native (New-SelfSignedCertificate +
  signtool). Route B prefers the native pe-sbat.exe for the .sbat patch and
  falls back to WSL objdump/objcopy only when pe-sbat is absent; signing stays
  native with signtool. See docs/development/native-pe-sbat-tool.md.

  Trust model: per-machine. The .cer/.der trusts exactly the binaries signed
  with THIS key - keep the .pfx private, never reuse across machines, and
  re-sign on every loader update (the signature covers bytes; assets/*.bin are
  not PE-verified and need no signing).

.PARAMETER Route
  A (default), B, or AB. Case-insensitive.

.PARAMETER OutDir
  Output directory (default: current directory). Route A artifacts stay here;
  Route B artifacts go to <OutDir>\route-b\.

.PARAMETER SignPath
  Loader EFI to sign (Route A) and/or patch+sign into grubx64.efi (Route B).
  Route A signs a copy; the input is never modified.

.PARAMETER ShimPath
  Microsoft-signed shimx64.efi. Auto-detected in OutDir/route-b, the script
  directory, or the WSL distribution when omitted.

.PARAMETER Mmx64Path
  MokManager mmx64.efi. Auto-detected next to the shim or in the WSL
  distribution when omitted.

.PARAMETER UsbRoot
  Stage the four EFI/BOOT files into this FAT32 root. Existing files are
  backed up; assets at the volume root are never touched.

.PARAMETER SbatVersion
  SBAT component version. Default: read the EFI banner, fallback 1.

.PARAMETER WslDistro
  Optional WSL distribution name for the Route B objcopy/objdump fallback.

.PARAMETER PeSbatPath
  Optional native pe-sbat.exe. When omitted, the script looks next to itself,
  in OutDir, then on PATH; WSL objcopy is used only if none is found.

.PARAMETER HashEnroll
  Route B hash-enrollment variant: no key, no signature, no MOK.der.

.PARAMETER NoShim
  Produce grubx64.efi only; skip shim/mmx64 detection and staging.

.PARAMETER Check
  Check tools/PE state and print the plan; write nothing.

.PARAMETER Force
  Overwrite existing artifacts; allow a UsbRoot that looks like the system ESP.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\make-secureboot-cert.ps1 -Route A -OutDir . -SignPath E:\BOOTX64.EFI

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\make-secureboot-cert.ps1 -Route B -SignPath .\BOOTX64.EFI -OutDir .\out -UsbRoot G:\

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\make-secureboot-cert.ps1 -Route AB -SignPath .\BOOTX64.EFI -OutDir .\out -ShimPath .\shimx64.efi.signed -Mmx64Path .\mmx64.efi
#>
param(
  [ValidateSet('A', 'B', 'AB')]
  [string]$Route = 'A',
  [string]$OutDir = ".",
  [string]$SignPath = "",
  [string]$Subject = "NVUU-SB",
  [string]$ShimPath = "",
  [string]$Mmx64Path = "",
  [string]$UsbRoot = "",
  [string]$SbatVersion = "",
  [string]$WslDistro = "",
  [string]$PeSbatPath = "",
  [switch]$HashEnroll,
  [switch]$NoShim,
  [switch]$Check,
  [switch]$Force
)
$ErrorActionPreference = "Stop"
$Route = $Route.ToUpperInvariant()

function Write-Say {
  param([string]$Message)
  Write-Host $Message
}

function Write-Warn {
  param([string]$Message)
  Write-Warning $Message
}

# --- option validation --------------------------------------------------------

$DO_A = ($Route -eq 'A' -or $Route -eq 'AB')
$DO_B = ($Route -eq 'B' -or $Route -eq 'AB')

if ($HashEnroll -and -not $DO_B) {
  throw "-HashEnroll is a Route B variant; use -Route B or -Route AB."
}
if (-not $DO_B -and ($ShimPath -or $Mmx64Path -or $UsbRoot -or $NoShim -or $PeSbatPath)) {
  throw "shim/mmx64/usb-root/no-shim/pe-sbat options are Route B only."
}
if ($NoShim -and $UsbRoot) {
  throw "-UsbRoot needs shim and mmx64; do not combine it with -NoShim."
}
if ($UsbRoot -and -not $SignPath -and -not $Check) {
  throw "-UsbRoot needs a built grubx64.efi; pass a loader with -SignPath."
}
if ($SignPath -and -not (Test-Path -LiteralPath $SignPath -PathType Leaf)) {
  throw "loader not found: $SignPath"
}
if ($UsbRoot -and -not (Test-Path -LiteralPath $UsbRoot -PathType Container)) {
  throw "usb-root is not a directory: $UsbRoot"
}

$NeedKey = $DO_A -or ($DO_B -and -not $HashEnroll)
$NeedMok = $DO_B -and -not $HashEnroll
$OutDir = [IO.Path]::GetFullPath($OutDir)
$BOut = Join-Path $OutDir 'route-b'
$EfiBoot = Join-Path $BOut 'EFI\BOOT'

$stamp = Get-Date -Format 'yyyyMMdd'
$backupStamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$hn = ($env:COMPUTERNAME -replace '[^A-Za-z0-9_-]', '')
if (-not $hn) { $hn = 'nvuefi' }
$cn = "$Subject-$hn-$stamp"

# --- PE helpers ---------------------------------------------------------------

function Get-AlignedUp {
  param([uint64]$Value, [uint64]$Alignment)
  if ($Alignment -eq 0) { throw "SectionAlignment is 0." }
  return [uint64]([math]::Ceiling([double]$Value / [double]$Alignment) * [double]$Alignment)
}

function Get-PeInfo {
  param([Parameter(Mandatory = $true)][string]$Path)
  if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
    throw "file not found: $Path"
  }
  $full = (Resolve-Path -LiteralPath $Path).Path
  $bytes = [IO.File]::ReadAllBytes($full)
  if ($bytes.Length -lt 0x40) { throw "not a PE (too short): $full" }
  if ($bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) { throw "not a PE (no MZ): $full" }
  $pe = [BitConverter]::ToUInt32($bytes, 0x3C)
  if (($pe + 24) -gt $bytes.Length) { throw "not a PE (bad e_lfanew): $full" }
  if ($bytes[$pe] -ne 0x50 -or $bytes[$pe + 1] -ne 0x45 -or $bytes[$pe + 2] -ne 0 -or $bytes[$pe + 3] -ne 0) {
    throw "not a PE (no PE signature): $full"
  }
  $numSections = [BitConverter]::ToUInt16($bytes, $pe + 6)
  $optSize = [BitConverter]::ToUInt16($bytes, $pe + 20)
  $opt = $pe + 24
  if (($opt + $optSize) -gt $bytes.Length) { throw "PE optional header truncated: $full" }
  $magic = [BitConverter]::ToUInt16($bytes, $opt)
  $is64 = ($magic -eq 0x20B)
  if (-not $is64 -and $magic -ne 0x10B) {
    throw ("unsupported PE optional header magic 0x{0:X}" -f $magic)
  }
  if ($is64) {
    $imageBase = [BitConverter]::ToUInt64($bytes, $opt + 24)
    $numDirs = [BitConverter]::ToUInt32($bytes, $opt + 108)
    $dirOff = $opt + 112
  } else {
    $imageBase = [uint64][BitConverter]::ToUInt32($bytes, $opt + 28)
    $numDirs = [BitConverter]::ToUInt32($bytes, $opt + 92)
    $dirOff = $opt + 96
  }
  $sectionAlign = [BitConverter]::ToUInt32($bytes, $opt + 32)
  $fileAlign = [BitConverter]::ToUInt32($bytes, $opt + 36)
  $sizeOfImage = [BitConverter]::ToUInt32($bytes, $opt + 56)
  $sizeOfHeaders = [BitConverter]::ToUInt32($bytes, $opt + 60)
  $checkSum = [BitConverter]::ToUInt32($bytes, $opt + 64)

  $certOff = [uint32]0
  $certSize = [uint32]0
  if ($numDirs -ge 5 -and ($dirOff + 40) -le ($opt + $optSize) -and ($dirOff + 40) -le $bytes.Length) {
    $certOff = [BitConverter]::ToUInt32($bytes, $dirOff + 32)
    $certSize = [BitConverter]::ToUInt32($bytes, $dirOff + 36)
  }

  $secOff = $opt + $optSize
  $sections = @()
  for ($i = 0; $i -lt $numSections; $i++) {
    $o = $secOff + ($i * 40)
    if (($o + 40) -gt $bytes.Length) { throw "PE section table truncated: $full" }
    [byte[]]$nameBytes = $bytes[$o..($o + 7)]
    $name = [Text.Encoding]::ASCII.GetString($nameBytes).TrimEnd([char]0)
    $sections += [pscustomobject]@{
      Index            = $i
      Name             = $name
      VirtualSize      = [BitConverter]::ToUInt32($bytes, $o + 8)
      VirtualAddress   = [BitConverter]::ToUInt32($bytes, $o + 12)
      SizeOfRawData    = [BitConverter]::ToUInt32($bytes, $o + 16)
      PointerToRawData = [BitConverter]::ToUInt32($bytes, $o + 20)
    }
  }
  $hasSbat = $false
  foreach ($s in $sections) {
    if ($s.Name -eq '.sbat') { $hasSbat = $true }
  }

  return [pscustomobject]@{
    Path               = $full
    Is64               = $is64
    ImageBase          = [uint64]$imageBase
    SectionAlignment   = [uint32]$sectionAlign
    FileAlignment      = [uint32]$fileAlign
    SizeOfImage        = [uint32]$sizeOfImage
    SizeOfHeaders      = [uint32]$sizeOfHeaders
    CheckSum           = [uint32]$checkSum
    NumberOfSections   = [int]$numSections
    Sections           = $sections
    CertificateOffset  = [uint32]$certOff
    CertificateSize    = [uint32]$certSize
    IsSigned           = ([uint32]$certSize -ne 0)
    HasSbat            = $hasSbat
  }
}

function Get-BannerVersion {
  param([string]$Path)
  $bytes = [IO.File]::ReadAllBytes($Path)
  $ascii = [Text.Encoding]::ASCII.GetString($bytes)
  $m = [regex]::Match($ascii, 'nv-uefi-unlocker v([0-9][0-9A-Za-z._-]*)')
  if ($m.Success) { return $m.Groups[1].Value }
  return ""
}

function Get-ShimSbatVersion {
  param([string]$Path)
  $bytes = [IO.File]::ReadAllBytes($Path)
  $ascii = [Text.Encoding]::ASCII.GetString($bytes)
  $m = [regex]::Match($ascii, 'shim,1,[^,\r\n]*,[^,\r\n]*,[^,\r\n]*')
  if ($m.Success) {
    $fields = $m.Value -split ','
    if ($fields.Count -ge 5) { return $fields[4] }
  }
  return ""
}

function Test-OldShimVersion {
  param([string]$Version)
  if (-not $Version) {
    Write-Warn "shim SBAT version not found; shim >= 15.3 is required for the SBAT check."
    return
  }
  $parts = $Version -split '\.'
  $major = 0
  $minor = 0
  if (-not [int]::TryParse($parts[0], [ref]$major)) {
    Write-Warn "cannot parse shim version '$Version'; expected >= 15.3."
    return
  }
  if ($parts.Count -gt 1) { [void][int]::TryParse(($parts[1] -replace '\D.*$', ''), [ref]$minor) }
  if ($major -lt 15 -or ($major -eq 15 -and $minor -lt 3)) {
    Write-Warn "shim SBAT version $Version is < 15.3; that shim does not enforce SBAT and its behaviour is not verified by this project."
  }
}

# --- signtool / WSL helpers ---------------------------------------------------

function Get-Signtool {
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
  return $signtool
}

function Find-PeSbat {
  param([string]$Explicit)
  if ($Explicit) {
    if (-not (Test-Path -LiteralPath $Explicit -PathType Leaf)) {
      throw "pe-sbat not found: $Explicit"
    }
    $full = (Resolve-Path -LiteralPath $Explicit).Path
    $v = ""
    try {
      $v = (& $full --version 2>$null | Out-String).Trim()
    } catch {
      throw "not a usable pe-sbat executable: $full"
    }
    if ($LASTEXITCODE -ne 0 -or $v -notmatch '^pe-sbat ') {
      throw "not a usable pe-sbat executable: $full"
    }
    return $full
  }
  $candidates = @()
  if ($PSScriptRoot) {
    $candidates += (Join-Path $PSScriptRoot 'pe-sbat.exe')
    $candidates += (Join-Path $PSScriptRoot 'pe-sbat')
  }
  $candidates += (Join-Path $OutDir 'pe-sbat.exe')
  $candidates += (Join-Path $OutDir 'pe-sbat')
  foreach ($p in $candidates) {
    if ($p -and (Test-Path -LiteralPath $p -PathType Leaf)) {
      try {
        $v = (& $p --version 2>$null | Out-String).Trim()
        if ($LASTEXITCODE -eq 0 -and $v -match '^pe-sbat ') {
          return (Resolve-Path -LiteralPath $p).Path
        }
      } catch {
        continue
      }
    }
  }
  $cmd = Get-Command pe-sbat -ErrorAction SilentlyContinue
  if ($cmd) {
    try {
      $v = (& $cmd.Source --version 2>$null | Out-String).Trim()
      if ($LASTEXITCODE -eq 0 -and $v -match '^pe-sbat ') { return $cmd.Source }
    } catch {
      return $null
    }
  }
  return $null
}

function Initialize-Wsl {
  param([switch]$Binutils)
  if (-not (Get-Command wsl.exe -ErrorAction SilentlyContinue)) {
    throw "WSL is not installed. Install WSL, or pass the needed files explicitly: -PeSbatPath for the patch, -ShimPath/-Mmx64Path for shim staging."
  }
  if (-not $Binutils) { return }
  $wslArgs = @()
  if ($WslDistro) { $wslArgs += @('-d', $WslDistro) }
  $wslArgs += @('-e', 'sh', '-c', 'command -v objdump >/dev/null 2>&1 && command -v objcopy >/dev/null 2>&1 && command -v wslpath >/dev/null 2>&1')
  & wsl.exe @wslArgs | Out-Null
  if ($LASTEXITCODE -ne 0) {
    throw "WSL is present but objdump/objcopy/wslpath are missing. Install binutils, or pass -PeSbatPath to use the native pe-sbat.exe."
  }
}

function Get-WslPath {
  param([string]$Path)
  $full = [IO.Path]::GetFullPath($Path)
  if ($full.StartsWith('\\')) {
    throw "WSL cannot access a UNC path: $full"
  }
  # WSL interop strips backslashes from native-command arguments; wslpath
  # accepts the forward-slash form on every drive.
  $full = $full.Replace('\', '/')
  $wslArgs = @()
  if ($WslDistro) { $wslArgs += @('-d', $WslDistro) }
  $wslArgs += @('-e', 'wslpath', '-a', '--', $full)
  $out = & wsl.exe @wslArgs
  if ($LASTEXITCODE -ne 0) {
    throw "wslpath failed for $full"
  }
  return (($out | Select-Object -Last 1).ToString().Trim())
}

function Add-SbatSection {
  param(
    [string]$InputPath,
    [string]$OutputPath,
    [string]$SbatFile,
    [uint64]$Vma,
    [string]$PeSbat = ""
  )
  if ($PeSbat) {
    & $PeSbat add-sbat --input $InputPath --output $OutputPath --sbat $SbatFile
    if ($LASTEXITCODE -ne 0) {
      throw "pe-sbat failed (exit $LASTEXITCODE)."
    }
    return
  }
  $inWsl = Get-WslPath $InputPath
  $outWsl = Get-WslPath $OutputPath
  $sbatWsl = Get-WslPath $SbatFile
  $vmaArg = "0x{0:X}" -f $Vma
  $wslArgs = @()
  if ($WslDistro) { $wslArgs += @('-d', $WslDistro) }
  $wslArgs += @('-e', 'objcopy', '--add-section', ".sbat=$sbatWsl", '--change-section-vma', ".sbat=$vmaArg", $inWsl, $outWsl)
  & wsl.exe @wslArgs
  if ($LASTEXITCODE -ne 0) {
    throw "objcopy failed (exit $LASTEXITCODE)."
  }
}

function Find-WslCandidate {
  param([string[]]$Candidates)
  if (-not $Candidates -or $Candidates.Count -eq 0) { return $null }
  $script = 'for p in "$@"; do if [ -f "$p" ]; then echo "$p"; exit 0; fi; done; exit 1'
  $wslArgs = @()
  if ($WslDistro) { $wslArgs += @('-d', $WslDistro) }
  $wslArgs += @('-e', 'sh', '-c', $script, 'sh') + $Candidates
  $out = & wsl.exe @wslArgs 2>$null
  if ($LASTEXITCODE -eq 0) {
    return (($out | Select-Object -First 1).ToString().Trim())
  }
  return $null
}

function Copy-WslFile {
  param([string]$WslSource, [string]$WindowsDest)
  $destWsl = Get-WslPath $WindowsDest
  $wslArgs = @()
  if ($WslDistro) { $wslArgs += @('-d', $WslDistro) }
  $wslArgs += @('-e', 'cp', $WslSource, $destWsl)
  & wsl.exe @wslArgs
  if ($LASTEXITCODE -ne 0) {
    throw "WSL copy failed: $WslSource -> $WindowsDest"
  }
}

# --- output helpers -----------------------------------------------------------

function Ensure-OutputFile {
  param([string]$Path)
  if (Test-Path -LiteralPath $Path) {
    if (-not $Force) {
      throw "refusing to overwrite '$Path' (use -Force)."
    }
    Remove-Item -LiteralPath $Path -Force
  }
}

function New-SbatFile {
  param([string]$Path, [string]$Version)
  $text = "sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md`n" +
    "nvuefi,1,nv-uefi-unlocker,nv-uefi-unlocker,$Version,https://github.com/physicsdolphin/nv-uefi-unlocker`n"
  $enc = New-Object System.Text.UTF8Encoding($false)
  [IO.File]::WriteAllText($Path, $text, $enc)
}

function Copy-WithBackup {
  param([string]$Source, [string]$Dest, [string]$Stamp)
  if (Test-Path -LiteralPath $Dest) {
    $bak = "$Dest.bak-$Stamp"
    $n = 1
    while (Test-Path -LiteralPath $bak) {
      $bak = "$Dest.bak-$Stamp-$n"
      $n++
    }
    Copy-Item -LiteralPath $Dest -Destination $bak -Force
    Write-Say "      backup $Dest -> $bak"
  }
  Copy-Item -LiteralPath $Source -Destination $Dest -Force
  $h1 = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash
  $h2 = (Get-FileHash -LiteralPath $Dest -Algorithm SHA256).Hash
  if ($h1 -ne $h2) { throw "copy verification failed: $Dest" }
}

# --- certificate --------------------------------------------------------------

# Validate the loader before generating any key material, so a signed/non-PE
# input does not leave a fresh private key behind.
$PE_PRE = $null
if ($SignPath) {
  $PE_PRE = Get-PeInfo $SignPath
  if ($DO_B -and $PE_PRE.IsSigned) {
    throw "Route B input is already signed; pass the unsigned BOOTX64.EFI (add .sbat before signing)."
  }
}
if ($Check -and $SignPath -and ($DO_A -or ($DO_B -and -not $HashEnroll))) {
  if (-not (Get-Signtool)) { throw "signtool.exe not found (install the Windows SDK or add it to PATH)." }
}

$pfxPassword = ""
$pfxPath = ""
$cerPath = ""
$mokPfx = ""
$mokDer = ""

if ($NeedKey) {
  if ($DO_A) {
    $pfxPath = Join-Path $OutDir "$cn.pfx"
    $cerPath = Join-Path $OutDir "$cn.cer"
  }
  if ($NeedMok) {
    $mokPfx = Join-Path $BOut 'MOK.pfx'
    $mokDer = Join-Path $BOut 'MOK.der'
    if (-not $pfxPath) {
      $pfxPath = $mokPfx
      $cerPath = $mokDer
    }
  }

  $chars = 'abcdefghjkmnpqrstuvwxyzABCDEFGHJKMNPQRSTUVWXYZ23456789'.ToCharArray()
  $pfxPassword = -join (1..20 | ForEach-Object { $chars | Get-Random })

  if ($Check) {
    Write-Say "[check] would create certificate CN=$cn (RSA3072, 10y)"
    Write-Say "[check] would export $pfxPath / $cerPath"
  } else {
    Write-Host "[1/4] generating per-machine code-signing cert (RSA3072, 10y): CN=$cn"
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=$cn" `
      -KeyAlgorithm RSA -KeyLength 3072 -KeyExportPolicy Exportable `
      -CertStoreLocation 'Cert:\CurrentUser\My' -NotAfter (Get-Date).AddYears(10)

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("nvuefi-sb-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $tmpPfx = Join-Path $tmp "$cn.pfx"
    $tmpCer = Join-Path $tmp "$cn.cer"
    $secure = ConvertTo-SecureString -String $pfxPassword -AsPlainText -Force
    Export-PfxCertificate -Cert $cert -FilePath $tmpPfx -Password $secure | Out-Null
    Export-Certificate -Cert $cert -FilePath $tmpCer -Type CERT | Out-Null

    if ($DO_A) {
      New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
      Ensure-OutputFile $pfxPath
      Ensure-OutputFile $cerPath
      Copy-Item -LiteralPath $tmpPfx -Destination $pfxPath
      Copy-Item -LiteralPath $tmpCer -Destination $cerPath
    }
    if ($NeedMok) {
      New-Item -ItemType Directory -Force -Path $BOut | Out-Null
      Ensure-OutputFile $mokPfx
      Ensure-OutputFile $mokDer
      Copy-Item -LiteralPath $tmpPfx -Destination $mokPfx
      Copy-Item -LiteralPath $tmpCer -Destination $mokDer
    }
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue

    Write-Say "      thumbprint: $($cert.Thumbprint)"
    Write-Say "      wrote $pfxPath / $cerPath"
    if ($NeedMok -and $DO_A) {
      Write-Say "      Route B uses the same certificate: $mokPfx / $mokDer"
    }
  }
} elseif ($DO_B -and $HashEnroll) {
  Write-Say "      hash-enrollment variant: no MOK key/certificate generated"
}

# --- Route A: sign a copy -----------------------------------------------------

$A_SIGNED = ""
if ($DO_A) {
  if ($SignPath) {
    $leaf = Split-Path -Leaf $SignPath
    if ($leaf -match '\.efi$') {
      $signedLeaf = $leaf -replace '\.efi$', '.signed.efi'
    } else {
      $signedLeaf = "$leaf.signed"
    }
    $A_SIGNED = Join-Path $OutDir $signedLeaf
    if ([IO.Path]::GetFullPath($A_SIGNED) -eq [IO.Path]::GetFullPath($SignPath)) {
      throw "signed output would overwrite the input: $A_SIGNED"
    }
    if ($Check) {
      Write-Say "[check] would copy $SignPath -> $A_SIGNED and signtool-sign the copy"
    } else {
      $signtool = Get-Signtool
      if (-not $signtool) {
        throw "signtool.exe not found (install the Windows SDK or add signtool to PATH)."
      }
      New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
      Ensure-OutputFile $A_SIGNED
      Copy-Item -LiteralPath $SignPath -Destination $A_SIGNED
      Write-Host "[3/4] signing $A_SIGNED (Route A: firmware db)"
      & $signtool sign /fd SHA256 /p $pfxPassword /f $pfxPath $A_SIGNED | Out-Null
      if ($LASTEXITCODE -ne 0) { throw "signtool failed (exit $LASTEXITCODE)." }
      $sig = Get-AuthenticodeSignature -LiteralPath $A_SIGNED
      if (-not $sig.SignerCertificate -or $sig.Status -eq 'HashMismatch') {
        throw "signature verification failed: $A_SIGNED ($($sig.Status))"
      }
      Write-Say "      wrote $A_SIGNED"
      Write-Say "      signer: $($sig.SignerCertificate.Subject) status=$($sig.Status) (NotTrusted/UnknownError is expected for a self-enrolled CA)"
      Write-Say "      sha256 $((Get-FileHash -LiteralPath $A_SIGNED -Algorithm SHA256).Hash.ToLowerInvariant())"
    }
  } else {
    Write-Say "[3/4] no -SignPath given - sign later:"
    Write-Say "      signtool sign /fd SHA256 /p <PFX password> /f `"$pfxPath`" <BOOTX64.EFI>"
  }
}

# --- Route B: .sbat, sign, stage ---------------------------------------------

$PeSbat = $null
if ($DO_B) { $PeSbat = Find-PeSbat $PeSbatPath }

$B_GRUB = ""
$SHIM_STAGED = $false
if ($DO_B) {
  if ($SignPath) {
    Write-Host "[2/4] Route B: checking $SignPath"
    $pe = if ($PE_PRE) { $PE_PRE } else { Get-PeInfo $SignPath }
    if ($pe.IsSigned) {
      throw "Route B input is already signed; pass the unsigned BOOTX64.EFI (add .sbat before signing)."
    }

    $patched = $SignPath
    if ($pe.HasSbat) {
      Write-Say "      .sbat already present; skipping section patch"
    } else {
      $newVa = [uint64](Get-AlignedUp $pe.SizeOfImage $pe.SectionAlignment)
      $vma = [uint64]$pe.ImageBase + $newVa
      $vmaHex = "0x{0:X}" -f $vma
      Write-Say ("      ImageBase=0x{0:X} SizeOfImage=0x{1:X} SectionAlignment=0x{2:X}" -f $pe.ImageBase, $pe.SizeOfImage, $pe.SectionAlignment)
      Write-Say "      .sbat VMA = $vmaHex"

      $ver = $SbatVersion
      if (-not $ver) { $ver = Get-BannerVersion $SignPath }
      if (-not $ver) { $ver = '1' }
      $ver = ($ver -replace '[^A-Za-z0-9._-]', '_')
      if (-not $ver) { $ver = '1' }

      # The .sbat patch uses native pe-sbat when available; WSL objcopy is
      # the fallback (and the only reason Route B ever needs WSL).
      if (-not $PeSbat) { Initialize-Wsl -Binutils }
      if ($PeSbat) {
        Write-Say ("      patch tool: {0} (native)" -f $PeSbat)
      } else {
        Write-Say "      patch tool: WSL objcopy (fallback)"
      }
      if ($Check) {
        if ($PeSbat) {
          Write-Say "[check] would write sbat.csv and run pe-sbat add-sbat --input ... --output ... --sbat ..."
        } else {
          Write-Say "[check] would write sbat.csv and objcopy --add-section .sbat=... --change-section-vma .sbat=$vmaHex"
        }
      } else {
        New-Item -ItemType Directory -Force -Path $EfiBoot | Out-Null
        $sbatFile = Join-Path $BOut 'sbat.csv'
        Ensure-OutputFile $sbatFile
        New-SbatFile $sbatFile $ver

        $patched = Join-Path $BOut 'BOOTX64.sbat.efi'
        Ensure-OutputFile $patched
        Add-SbatSection -InputPath $SignPath -OutputPath $patched -SbatFile $sbatFile -Vma $vma -PeSbat $PeSbat

        $pe2 = Get-PeInfo $patched
        if ($pe2.NumberOfSections -ne ($pe.NumberOfSections + 1)) {
          throw "section count did not grow: $($pe.NumberOfSections) -> $($pe2.NumberOfSections)"
        }
        if (-not $pe2.HasSbat) { throw "patch output has no .sbat section." }
        $sbatSection = $pe2.Sections | Where-Object { $_.Name -eq '.sbat' } | Select-Object -First 1
        $sbatLen = (Get-Item -LiteralPath $sbatFile).Length
        $expectedSize = $newVa + (Get-AlignedUp $sbatLen $pe.SectionAlignment)
        if ($pe2.SizeOfImage -ne $expectedSize) {
          throw ("SizeOfImage mismatch: expected 0x{0:X}, got 0x{1:X}" -f $expectedSize, $pe2.SizeOfImage)
        }
        if ($sbatSection.VirtualAddress -ne $newVa) {
          throw (".sbat VA mismatch: expected 0x{0:X}, got 0x{1:X}" -f $newVa, $sbatSection.VirtualAddress)
        }
        if ($sbatSection.VirtualSize -ne $sbatLen) {
          throw (".sbat VirtualSize mismatch: expected 0x{0:X}, got 0x{1:X}" -f $sbatLen, $sbatSection.VirtualSize)
        }
        Write-Say ("      .sbat added: sections {0} -> {1}, SizeOfImage 0x{2:X} -> 0x{3:X}" -f $pe.NumberOfSections, $pe2.NumberOfSections, $pe.SizeOfImage, $pe2.SizeOfImage)
      }
    }

    $B_GRUB = Join-Path $BOut 'grubx64.efi'
    if ($Check) {
      if ($HashEnroll) {
        Write-Say "[check] would copy the patched loader to $B_GRUB (hash enrollment, unsigned)"
      } else {
        Write-Say "[check] would signtool-sign the patched loader -> $B_GRUB"
      }
    } else {
      New-Item -ItemType Directory -Force -Path $BOut | Out-Null
      Ensure-OutputFile $B_GRUB
      if ($HashEnroll) {
        Copy-Item -LiteralPath $patched -Destination $B_GRUB
        Write-Say "      wrote $B_GRUB (hash enrollment: unsigned; MokManager hashes the PE image)"
      } else {
        $signtool = Get-Signtool
        if (-not $signtool) {
          throw "signtool.exe not found (install the Windows SDK or add signtool to PATH)."
        }
        Copy-Item -LiteralPath $patched -Destination $B_GRUB
        Write-Host "[3/4] signing $B_GRUB (Route B: MOK)"
        & $signtool sign /fd SHA256 /p $pfxPassword /f $pfxPath $B_GRUB | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "signtool failed (exit $LASTEXITCODE)." }
        $sig = Get-AuthenticodeSignature -LiteralPath $B_GRUB
        if (-not $sig.SignerCertificate -or $sig.Status -eq 'HashMismatch') {
          throw "signature verification failed: $B_GRUB ($($sig.Status))"
        }
        if (-not (Get-PeInfo $B_GRUB).HasSbat) { throw "signing removed the .sbat section." }
        Write-Say "      signer: $($sig.SignerCertificate.Subject) status=$($sig.Status) (NotTrusted/UnknownError is expected for a self-enrolled CA)"
      }
      Write-Say "      sha256 $((Get-FileHash -LiteralPath $B_GRUB -Algorithm SHA256).Hash.ToLowerInvariant())"
    }

    if (-not $NoShim) {
      $shim = $ShimPath
      $mmx = $Mmx64Path
      if (-not $shim) {
        foreach ($p in @(
            (Join-Path $BOut 'shimx64.efi.signed'),
            (Join-Path $BOut 'shimx64.efi'),
            (Join-Path $OutDir 'shimx64.efi.signed'),
            (Join-Path $OutDir 'shimx64.efi'),
            (Join-Path $PSScriptRoot 'shimx64.efi.signed'),
            (Join-Path $PSScriptRoot 'shimx64.efi')
          )) {
          if ($p -and (Test-Path -LiteralPath $p -PathType Leaf)) { $shim = $p; break }
        }
      }
      if (-not $mmx) {
        foreach ($p in @(
            (Join-Path $BOut 'mmx64.efi'),
            (Join-Path $OutDir 'mmx64.efi'),
            (Join-Path $PSScriptRoot 'mmx64.efi')
          )) {
          if ($p -and (Test-Path -LiteralPath $p -PathType Leaf)) { $mmx = $p; break }
        }
      }

      if (-not $shim -or -not $mmx) {
        Initialize-Wsl
        if (-not $shim) {
          $shim = Find-WslCandidate @(
            '/usr/lib/shim/shimx64.efi.signed',
            '/usr/lib/shim/shimx64.efi',
            '/usr/share/shim-signed/shimx64.efi',
            '/usr/lib/shim-signed/shimx64.efi',
            '/boot/efi/EFI/ubuntu/shimx64.efi',
            '/boot/efi/EFI/fedora/shimx64.efi',
            '/boot/efi/EFI/debian/shimx64.efi',
            '/boot/efi/EFI/opensuse/shimx64.efi'
          )
        }
        if (-not $mmx) {
          $mmx = Find-WslCandidate @(
            '/usr/lib/shim/mmx64.efi',
            '/usr/share/shim-signed/mmx64.efi',
            '/usr/lib/shim-signed/mmx64.efi',
            '/boot/efi/EFI/ubuntu/mmx64.efi',
            '/boot/efi/EFI/fedora/mmx64.efi',
            '/boot/efi/EFI/debian/mmx64.efi',
            '/boot/efi/EFI/opensuse/mmx64.efi'
          )
        }
      }

      if ($shim -and $mmx) {
        if ($shim.StartsWith('/')) {
          if ($Check) {
            Write-Say "[check] would copy WSL shim $shim -> $EfiBoot\BOOTX64.EFI"
          } else {
            New-Item -ItemType Directory -Force -Path $EfiBoot | Out-Null
            Ensure-OutputFile (Join-Path $EfiBoot 'BOOTX64.EFI')
            Copy-WslFile $shim (Join-Path $EfiBoot 'BOOTX64.EFI')
            $shim = Join-Path $EfiBoot 'BOOTX64.EFI'
          }
        }
        if ($mmx.StartsWith('/')) {
          if ($Check) {
            Write-Say "[check] would copy WSL mmx64 $mmx -> $EfiBoot\mmx64.efi"
          } else {
            New-Item -ItemType Directory -Force -Path $EfiBoot | Out-Null
            Ensure-OutputFile (Join-Path $EfiBoot 'mmx64.efi')
            Copy-WslFile $mmx (Join-Path $EfiBoot 'mmx64.efi')
            $mmx = Join-Path $EfiBoot 'mmx64.efi'
          }
        }

        if (-not $Check) {
          if (-not (Test-Path -LiteralPath $shim)) { throw "shim not found: $shim" }
          if (-not (Test-Path -LiteralPath $mmx)) { throw "mmx64 not found: $mmx" }
          [void](Get-PeInfo $shim)
          [void](Get-PeInfo $mmx)
          $ver = Get-ShimSbatVersion $shim
          if ($ver) { Write-Say "      shim SBAT version: $ver" }
          Test-OldShimVersion $ver
          try {
            $shimSig = Get-AuthenticodeSignature -LiteralPath $shim
            if (-not $shimSig.SignerCertificate -or $shimSig.SignerCertificate.Subject -notmatch 'Microsoft') {
              Write-Warn "shim signer does not look like Microsoft: $shim"
            }
          } catch {
            Write-Warn "could not read the shim signature: $shim"
          }

          New-Item -ItemType Directory -Force -Path $EfiBoot | Out-Null
          if ($shim -ne (Join-Path $EfiBoot 'BOOTX64.EFI')) {
            Ensure-OutputFile (Join-Path $EfiBoot 'BOOTX64.EFI')
            Copy-Item -LiteralPath $shim -Destination (Join-Path $EfiBoot 'BOOTX64.EFI')
          }
          if ($mmx -ne (Join-Path $EfiBoot 'mmx64.efi')) {
            Ensure-OutputFile (Join-Path $EfiBoot 'mmx64.efi')
            Copy-Item -LiteralPath $mmx -Destination (Join-Path $EfiBoot 'mmx64.efi')
          }
          Ensure-OutputFile (Join-Path $EfiBoot 'grubx64.efi')
          Copy-Item -LiteralPath $B_GRUB -Destination (Join-Path $EfiBoot 'grubx64.efi')
          if ($NeedMok) {
            Ensure-OutputFile (Join-Path $EfiBoot 'MOK.der')
            Copy-Item -LiteralPath $mokDer -Destination (Join-Path $EfiBoot 'MOK.der')
          }
          if ($NeedMok) {
            Write-Say "      staged $EfiBoot\{BOOTX64.EFI,grubx64.efi,mmx64.efi,MOK.der}"
          } else {
            Write-Say "      staged $EfiBoot\{BOOTX64.EFI,grubx64.efi,mmx64.efi}"
          }
          $SHIM_STAGED = $true
        }
      } else {
        Write-Warn "shim/mmx64 not found; $B_GRUB was produced but the four-file layout is incomplete."
        Write-Say "      Install shim-signed / shim-x64 or pass -ShimPath and -Mmx64Path."
      }
    }
  } else {
    Write-Say "[2/4] no -SignPath given - Route B steps after building the loader:"
    if (-not $HashEnroll) {
      Write-Say "      objdump -h BOOTX64.EFI | grep -i sbat"
      Write-Say "      # if absent, run: pe-sbat add-sbat --input BOOTX64.EFI --output grubx64.efi --sbat sbat.csv"
      Write-Say "      # (fallback: VMA = ImageBase + align_up(SizeOfImage, SectionAlignment); objcopy --add-section .sbat=... --change-section-vma .sbat=<VMA>)"
      Write-Say "      signtool sign /fd SHA256 /p <PFX password> /f `"$pfxPath`" grubx64.efi"
    } else {
      Write-Say "      objdump -h BOOTX64.EFI | grep -i sbat"
      Write-Say "      # add .sbat as above, then enrol the PE image hash in MokManager"
      Write-Say "      # ('Enroll hash from disk' -> grubx64.efi; never a Get-FileHash value)"
    }
  }
}

# --- USB staging --------------------------------------------------------------

if ($UsbRoot) {
  if ($Check) {
    Write-Say "[check] would stage $EfiBoot into $UsbRoot\EFI\BOOT with backups"
  } else {
    if (-not $B_GRUB -or -not (Test-Path -LiteralPath $B_GRUB)) {
      throw "-UsbRoot needs a built grubx64.efi; pass a loader with -SignPath."
    }
    $bootMgr = Join-Path $UsbRoot 'EFI\Microsoft\Boot\bootmgfw.efi'
    if ((Test-Path -LiteralPath $bootMgr) -and -not $Force) {
      throw "$UsbRoot looks like the system ESP (EFI\Microsoft\Boot\bootmgfw.efi); refusing without -Force."
    }
    $dest = Join-Path $UsbRoot 'EFI\BOOT'
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $names = @('BOOTX64.EFI', 'grubx64.efi', 'mmx64.efi')
    if ($NeedMok) { $names += 'MOK.der' }
    foreach ($n in $names) {
      $src = Join-Path $EfiBoot $n
      if (-not (Test-Path -LiteralPath $src)) {
        throw "staging source missing: $src (shim/mmx64 or MOK.der not found?)"
      }
    }
    foreach ($n in $names) {
      $src = Join-Path $EfiBoot $n
      Copy-WithBackup -Source $src -Dest (Join-Path $dest $n) -Stamp $backupStamp
    }
    $bins = Get-ChildItem -LiteralPath $UsbRoot -Filter '*.bin' -File -ErrorAction SilentlyContinue
    if (-not $bins) {
      Write-Warn "no *.bin assets at $UsbRoot; run make-usbroot first (assets stay at the volume root)."
    }
    Write-Say "      staged the EFI/BOOT layout into $dest"
  }
}

# --- final walkthrough --------------------------------------------------------

if ($DO_A) {
  Write-Host ""
  Write-Host "Route A (firmware db) artifacts:"
  if ($DO_A) {
    Write-Host "  $pfxPath"
    Write-Host "  $cerPath   <- enroll THIS into db (append only)"
  }
  if ($A_SIGNED) { Write-Host "  $A_SIGNED   <- signed loader copy (input left untouched)" }
  Write-Host ""
  Write-Host "BIOS db enrollment (Route A - APPEND only, never delete factory keys):"
  Write-Host "  1. Suspend BitLocker first (PCR7 changes): Suspend-BitLocker -RebootCount 1"
  Write-Host "  2. Copy the .cer onto the FAT32 USB stick."
  Write-Host "  3. BIOS -> Security -> Secure Boot -> Key Management -> Authorized Signatures (db) -> Append."
  Write-Host "  4. Select the .cer from the USB volume, save, reboot."
}

if ($DO_B) {
  Write-Host ""
  Write-Host "Route B (MOK + shim) artifacts:"
  Write-Host "  $BOut\grubx64.efi"
  if ($Check) {
    Write-Host "  (planned - check mode wrote nothing)"
  } elseif (-not $SignPath) {
    Write-Host "  (not built - no -SignPath)"
  }
  if (-not $NoShim) {
    if ($SHIM_STAGED -or $Check) {
      if ($NeedMok) {
        Write-Host "  $BOut\EFI\BOOT\{BOOTX64.EFI,grubx64.efi,mmx64.efi,MOK.der}"
      } else {
        Write-Host "  $BOut\EFI\BOOT\{BOOTX64.EFI,grubx64.efi,mmx64.efi}"
      }
    } else {
      Write-Host "  (EFI/BOOT not staged - shim/mmx64 not found)"
    }
  }
  if ($NeedMok) {
    Write-Host "  $pfxPath   (private key - never copy it to the USB stick)"
    Write-Host "  $mokDer"
  }
  Write-Host ""
  Write-Host "Route B steps:"
  Write-Host "  1. Suspend BitLocker first if enabled."
  Write-Host "  2. Put the EFI/BOOT files on the stick (or use -UsbRoot); assets stay at the volume root."
  Write-Host "  3. First boot: shim reports Verification failed: (0x1A) (expected). Press a key inside"
  Write-Host "     the 10-second 'Press any key to perform MOK management' window."
  if ($NeedMok) {
    Write-Host "     MokManager: Enroll key from disk -> MOK.der -> one-time password -> reboot and confirm Enroll."
  } else {
    Write-Host "     MokManager: Enroll hash from disk -> grubx64.efi (NOT a Get-FileHash value; MOK"
    Write-Host "     enrols the PE/Authenticode image hash). Every rebuild needs a fresh enrollment."
  }
  Write-Host "  4. Normal boots: shim (Microsoft-signed) -> your MOK/hash -> grubx64.efi -> chain back"
  Write-Host "     to bootmgfw, Secure Boot stays on."
  Write-Host ""
  Write-Host "Windows Route B uses native pe-sbat.exe for the .sbat patch when available; WSL"
  Write-Host "objcopy is only a fallback. Signing is native signtool. See docs/development/native-pe-sbat-tool.md."
}

if ($NeedKey -and -not $Check) {
  Write-Host ""
  Write-Host "PFX password (shown once): $pfxPassword"
}
