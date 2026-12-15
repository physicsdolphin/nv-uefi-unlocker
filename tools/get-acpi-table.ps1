# Read one ACPI table as Windows sees it (the firmware-table copy the OS
# consumed at boot) and verify patched bytes - the in-OS half of the
# \tx-acpi-patch.txt read-back evidence chain (#331 research).
# Read-only, no admin needed.
#
# Usage:
#   powershell -File get-acpi-table.ps1 -Table DSDT                 # dump to <Table>.aml + sha256
#   powershell -File get-acpi-table.ps1 -Table DSDT -Out live.aml
#   powershell -File get-acpi-table.ps1 -Table DSDT -Probe 0x5df:a400a3a3a3
#     (-Probe = hexoffset:hexbytes; prints MATCH/NO MATCH, exits 1 on NO MATCH)
param(
  [Parameter(Mandatory=$true)][string]$Table,
  [string]$Out = "",
  [string]$Probe = ""
)
$code = @'
using System;
using System.Runtime.InteropServices;
public static class AcpiTableReader {
  [DllImport("kernel32.dll", SetLastError=true)]
  public static extern uint GetSystemFirmwareTable(uint provider, uint table, IntPtr buf, uint len);
}
'@
Add-Type -TypeDefinition $code

function U32-BE([string]$s) {
  if ($s.Length -ne 4) { throw "table id must be 4 chars: $s" }
  $b = [Text.Encoding]::ASCII.GetBytes($s)
  # The 'ACPI' provider's table id is the signature assembled little-endian
  # (the value whose in-memory bytes spell the 4 chars): 'DSDT' -> 0x54445344.
  return [uint32]([int]$b[0] -bor (([int]$b[1]) -shl 8) -bor (([int]$b[2]) -shl 16) -bor (([int]$b[3]) -shl 24))
}

$provider = [uint32]0x41435049  # 'ACPI'
$tableId  = U32-BE $Table
$len = [AcpiTableReader]::GetSystemFirmwareTable($provider, $tableId, [IntPtr]::Zero, 0)
if ($len -eq 0) { "TABLE $Table : not present"; exit 2 }
$buf = [Runtime.InteropServices.Marshal]::AllocHGlobal([int64]$len)
[void][AcpiTableReader]::GetSystemFirmwareTable($provider, $tableId, $buf, $len)
$t = New-Object byte[] $len
[Runtime.InteropServices.Marshal]::Copy($buf, $t, 0, $len)
[Runtime.InteropServices.Marshal]::FreeHGlobal($buf)

$sha = [System.Security.Cryptography.SHA256]::Create()
$hash = ($sha.ComputeHash($t) | % { $_.ToString('x2') }) -join ''
"TABLE $Table len=$len sha256=$hash"
"  head: " + (($t[0..15] | % { $_.ToString('x2') }) -join ' ')

if ($Probe -ne "") {
  $parts = $Probe.Split(':')
  $off = [Convert]::ToInt32($parts[0], 16)
  $expect = $parts[1]
  $n = $expect.Length / 2
  if ($off + $n -gt $len) { "PROBE ${off}:$expect : OUT OF RANGE"; exit 1 }
  $got = (($t[$off..($off+$n-1)] | % { $_.ToString('x2') }) -join '')
  if ($got -eq $expect) {
    "PROBE {0:x}: {1} : MATCH" -f $off, $expect
  } else {
    "PROBE {0:x}: expected {1}, got {2} : NO MATCH (table not patched / different firmware)" -f $off, $expect, $got
    exit 1
  }
}

if ($Out -eq "" -and $Probe -eq "") { $Out = "$Table.aml" }
if ($Out -ne "") {
  [IO.File]::WriteAllBytes((Join-Path (Get-Location) $Out), $t)
  "written: $Out"
}
"DUMP_END"
