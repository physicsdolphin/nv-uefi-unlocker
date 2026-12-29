# One-shot, runs as SYSTEM at startup: enable GPC0.TPC0 on 10de:2730 before anyone signs in. Deletes its own task first.
$dir = 'C:\ProgramData\SmUnlockOnce'; $log = "$dir\result.log"; $exe = "$dir\ssdiag.exe"; $name = 'SmUnlockOnce'
function Say($m) { "$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss.fff') $m" | Out-File $log -Append -Encoding utf8 }
Say '=== startup task running'
Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue
if (Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue) { Say 'STOP: could not delete the task, nothing done'; exit 7 }
Say 'task deleted, this will not run again'
$t0 = Get-Date
if ((Get-FileHash $exe).Hash -ne '2DE4295620D1A6F2280F6566B07F9BC256F888E2A81D45EE239EFFECEA57BE1F') { Say 'STOP: ssdiag hash mismatch'; exit 9 }
$dev = $null
for ($i = 0; $i -lt 30; $i++) {
    $dev = @(Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -like 'PCI\VEN_10DE&DEV_2730*' })
    if ($dev.Count -eq 1 -and $dev[0].Status -eq 'OK') { break }; Start-Sleep 2
}
if ($dev.Count -ne 1 -or $dev[0].Status -ne 'OK') { Say 'STOP: GPU not ready'; exit 8 }
$id = $dev[0].InstanceId
function Run($arg, $tag, $ms) {
    $p = Start-Process $exe -ArgumentList $arg -RedirectStandardOutput "$dir\$tag.out" -RedirectStandardError "$dir\$tag.err" -WindowStyle Hidden -PassThru
    $null = $p.Handle; if ($p.WaitForExit($ms)) { return $p.ExitCode } else { return 'timeout' }
}
# only act when the EFI stage left the lock open and the target is the stock, unmarked cut
$rc = Run '--raw-io --select 2730 --read-offset 0x8200d8 --read-offset 0x820c38 --read-offset 0x820a40 --read-offset 0x8205c8 --read-offset 0x820788' 'check' 30000
$r = @{}; Get-Content "$dir\check.out" | ForEach-Object { if ($_ -match '^read (0x\w+) = (0x\w+)') { $r[$Matches[1]] = $Matches[2] } }
Say "check rc=$rc lock=$($r['0x8200d8']) status=$($r['0x820c38']) override=$($r['0x820a40']) defect=$($r['0x8205c8']) reconfig=$($r['0x820788'])"
if ($r['0x8200d8'] -ne '0xffffffff') { Say 'lock is closed (normal boot): nothing done'; exit 0 }
if ($r['0x820c38'] -ne '0x00000001' -or $r['0x820a40'] -ne '0x00000000' -or $r['0x8205c8'] -ne '0x00000000' -or $r['0x820788'] -ne '0x00000001') { Say 'STOP: core state is not the expected stock state'; exit 6 }
$key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\' + (Get-PnpDeviceProperty -InstanceId $id -KeyName 'DEVPKEY_Device_Driver').Data
$val = 'EnableRuntimePowerManagement'; $had = $val -in (Get-Item $key).GetValueNames()
try {
    if (-not $had) { New-ItemProperty -Path $key -Name $val -Value 0 -PropertyType DWord -Force | Out-Null; Say 'GPU idle power-down off for this driver start' }
    Say 'enabling GPC0 TPC0'
    $rc = Run '--ovr-race --sync-wpr --select 2730 --gpc 0 --ovr-mask 0x1' 'race' 60000
    Say "step exit $rc : $((Select-String "$dir\race.out" -Pattern 'RESULT=' | Select-Object -Last 1).Line)"
    for ($i = 0; $i -lt 6; $i++) {
        Start-Sleep 2; $d = Get-PnpDevice -InstanceId $id
        if ($d.Status -eq 'OK') { break }
        if ("$($d.Problem)" -match 'DISABLED') { Say 'GPU left disabled, enabling'; pnputil /enable-device "$id" | Out-Null }
    }
    Say "GPU status $($d.Status)"
} finally {
    if (-not $had) { Remove-ItemProperty -Path $key -Name $val -ErrorAction SilentlyContinue; Say "power-down setting removed again: $(-not ($val -in (Get-Item $key).GetValueNames()))" }
}
Start-Sleep 5
$e = @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; StartTime = $t0 } -ErrorAction SilentlyContinue | Where-Object { $_.ProviderName -match 'nvlddmkm|^Display$' })
Say "GPU driver errors so far: $($e.Count)"; Say '=== finished'
