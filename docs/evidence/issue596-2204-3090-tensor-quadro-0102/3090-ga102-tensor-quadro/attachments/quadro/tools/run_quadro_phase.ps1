param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("unlocked", "stock")]
    [string]$Phase,
    [int]$Repetitions = 3
)

$ErrorActionPreference = "Stop"
$root = "E:\Workspace\nVidia_UEFI_Unlock"
$evRoot = Join-Path $root "deploy\evidence\quadro-opengl-ab-20270102"
$outDir = Join-Path $evRoot $Phase
$benchScript = Join-Path $evRoot "shared\bench_opengl_quadro.py"
$py = "C:\Users\Administrator\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe"
$cudaProbe = Join-Path $root "deploy\cuda_sm_probe_ampere_fix.py"
$ssdiagRunner = Join-Path $root "deploy\run-ssdiag-via-driver.ps1"
$env:PYTHONIOENCODING = "utf-8"

New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$os = Get-CimInstance Win32_OperatingSystem
$now = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss.fff zzz")
$benchHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $benchScript).Hash.ToLower()
$loader = Get-Item -LiteralPath "F:\loader.log" -ErrorAction SilentlyContinue
$loaderTime = if ($loader) { $loader.LastWriteTime.ToString("yyyy-MM-dd HH:mm:ss.fff zzz") } else { "missing" }
$bootUsedF = $false
if ($loader) {
    $bootUsedF = [bool](([math]::Abs(($os.LastBootUpTime - $loader.LastWriteTime).TotalSeconds)) -le 600)
}

$processes = @(Get-Process -Name "3DMark*", "javaw", "furmark*", "steam*" -ErrorAction SilentlyContinue)
$processLines = @()
foreach ($p in $processes) {
    $processLines += "$($p.ProcessName) pid=$($p.Id) title=$($p.MainWindowTitle)"
}
$processLines | Set-Content -LiteralPath (Join-Path $outDir "processes-pre.txt") -Encoding UTF8
if ($processes.Count -gt 0) {
    throw "GPU benchmark/overlay processes are still running: $($processLines -join '; '). Close them before running the phase."
}

$smi = nvidia-smi --query-gpu=index,name,driver_version,vbios_version,pci.bus_id,power.limit,power.default_limit,power.max_limit,fan.speed,temperature.gpu,clocks.current.sm,utilization.gpu,memory.used,memory.total --format=csv,noheader
$smi | Set-Content -LiteralPath (Join-Path $outDir "nvidia-smi-pre.csv") -Encoding UTF8
nvidia-smi -q | Set-Content -LiteralPath (Join-Path $outDir "nvidia-smi-q-pre.txt") -Encoding UTF8

[ordered]@{
    Phase = $Phase
    CapturedLocal = $now
    LastBootUpTimeLocal = $os.LastBootUpTime.ToString("yyyy-MM-dd HH:mm:ss.fff zzz")
    OS = "$($os.Caption) $($os.Version) Build $($os.BuildNumber)"
    FLoaderLogLastWriteLocal = $loaderTime
    BootUsedF = $bootUsedF
    FanPercent = "see nvidia-smi-pre.csv"
    PowerLimitW = 350
    BenchScript = $benchScript
    BenchScriptSha256 = $benchHash
    Repetitions = $Repetitions
    Note = "Protocol: idle GPU, no 3DMark/Steam/FurMark processes, upstream bench_opengl_quadro.py unmodified, 1920x1080 FBO, 5 warmups + 30 timed iterations per workload, $Repetitions independent process runs."
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $outDir "boot.json") -Encoding UTF8

if (Test-Path -LiteralPath "F:\loader.log") {
    Copy-Item -LiteralPath "F:\loader.log" -Destination (Join-Path $outDir "loader.log-copy.txt") -Force
}
if (Test-Path -LiteralPath "F:\tx.ini") {
    Copy-Item -LiteralPath "F:\tx.ini" -Destination (Join-Path $outDir "tx.ini-copy.txt") -Force
}

& $py $cudaProbe 2>&1 | Tee-Object -FilePath (Join-Path $outDir "cuda-sm-pre.txt") | Out-Null
$ssPre = Join-Path $outDir "ssdiag-pre.txt"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $ssdiagRunner -OutputPath $ssPre | Out-Null
if ($LASTEXITCODE -ne 0) { throw "ssdiag pre failed with exit $LASTEXITCODE" }

$events = @()
$events += "Phase=$Phase start=$((Get-Date).ToString('yyyy-MM-dd HH:mm:ss.fff zzz')) bench_sha256=$benchHash repetitions=$Repetitions"
for ($i = 1; $i -le $Repetitions; $i++) {
    $raw = Join-Path $outDir "bench-run$i.json"
    $err = Join-Path $outDir "bench-run$i.stderr.txt"
    Remove-Item -LiteralPath $raw, $err -Force -ErrorAction SilentlyContinue
    $before = (nvidia-smi --query-gpu=fan.speed,temperature.gpu,power.draw,clocks.current.sm,utilization.gpu,power.limit --format=csv,noheader)
    $start = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss.fff zzz")
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $py -ArgumentList $benchScript -RedirectStandardOutput $raw -RedirectStandardError $err -NoNewWindow -PassThru -Wait
    $sw.Stop()
    $after = (nvidia-smi --query-gpu=fan.speed,temperature.gpu,power.draw,clocks.current.sm,utilization.gpu,power.limit --format=csv,noheader)
    $end = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss.fff zzz")
    $events += "run$i start=$start end=$end exit=$($p.ExitCode) elapsed_s=$([math]::Round($sw.Elapsed.TotalSeconds,3)) before=[$before] after=[$after]"
    if ($p.ExitCode -ne 0) {
        throw "benchmark run $i failed with exit $($p.ExitCode); see $err"
    }
    if (-not (Test-Path -LiteralPath $raw) -or (Get-Item -LiteralPath $raw).Length -lt 100) {
        throw "benchmark run $i produced no/short stdout: $raw"
    }
    if ($i -lt $Repetitions) { Start-Sleep -Seconds 2 }
}
$events += "Phase=$Phase end=$((Get-Date).ToString('yyyy-MM-dd HH:mm:ss.fff zzz'))"
$events | Set-Content -LiteralPath (Join-Path $outDir "bench-events.txt") -Encoding UTF8

$smiPost = nvidia-smi --query-gpu=index,name,driver_version,vbios_version,pci.bus_id,power.limit,power.default_limit,power.max_limit,fan.speed,temperature.gpu,clocks.current.sm,utilization.gpu,memory.used,memory.total --format=csv,noheader
$smiPost | Set-Content -LiteralPath (Join-Path $outDir "nvidia-smi-post.csv") -Encoding UTF8
nvidia-smi -q | Set-Content -LiteralPath (Join-Path $outDir "nvidia-smi-q-post.txt") -Encoding UTF8
& $py $cudaProbe 2>&1 | Tee-Object -FilePath (Join-Path $outDir "cuda-sm-post.txt") | Out-Null
$ssPost = Join-Path $outDir "ssdiag-post.txt"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File $ssdiagRunner -OutputPath $ssPost | Out-Null
if ($LASTEXITCODE -ne 0) { throw "ssdiag post failed with exit $LASTEXITCODE" }

$os2 = Get-CimInstance Win32_OperatingSystem
$events2 = @(Get-WinEvent -FilterHashtable @{ LogName = "System"; StartTime = $os2.LastBootUpTime; Level = 2, 3 } -ErrorAction SilentlyContinue | Where-Object {
    $_.ProviderName -match "nvlddmkm|Display|Kernel-PnP|WHEA|BugCheck" -or $_.Message -match "NVIDIA|nvlddmkm|2204|TDR|Xid"
})
$gpuErrLines = @(
    "CapturedLocal=$((Get-Date).ToString('yyyy-MM-dd HH:mm:ss.fff zzz'))",
    "gpu_error_events=$($events2.Count)",
    "Note: System log level 2-3 events for this boot matching nvlddmkm/Display/Kernel-PnP/WHEA/BugCheck or NVIDIA/TDR/Xid."
)
$gpuErrLines | Set-Content -LiteralPath (Join-Path $outDir "gpu-errors.txt") -Encoding UTF8

Write-Output "PHASE_DONE $Phase repetitions=$Repetitions out=$outDir"
