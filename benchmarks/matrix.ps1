param(
    [int]$Runs = 1,
    [int]$DurationSeconds = 60,
    [int]$IntervalSeconds = 5
)

$ErrorActionPreference = 'Stop'
$exe = Resolve-Path "$PSScriptRoot/../target/x86_64-pc-windows-msvc/release/otherwise.exe"
$hash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
Write-Output "SHA256=$hash"

$steps = [math]::Max(1, [int][math]::Floor($DurationSeconds / $IntervalSeconds))

foreach ($run in 1..$Runs) {
    $proc = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    try {
        for ($w = 0; $w -lt 30; $w++) {
            $proc.Refresh()
            if ($proc.HasExited) { throw "Otherwise exited unexpectedly with code $($proc.ExitCode)" }
            if ($proc.MainWindowHandle -ne 0) { break }
            Start-Sleep -Milliseconds 100
        }
        $proc.Refresh()
        if ($proc.HasExited -or $proc.MainWindowHandle -eq 0) {
            throw 'Không thấy cửa sổ chính'
        }

        $timer = [Diagnostics.Stopwatch]::StartNew()
        $wsSamples = [Collections.Generic.List[double]]::new()
        $pbSamples = [Collections.Generic.List[double]]::new()

        for ($i = 1; $i -le $steps; $i++) {
            $waitMs = [math]::Max(0, [int](($IntervalSeconds * 1000 * $i) - $timer.ElapsedMilliseconds))
            Start-Sleep -Milliseconds $waitMs
            $proc.Refresh()
            if ($proc.HasExited) { throw "Otherwise exited early at step $i" }

            $rows = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
            $ids = [Collections.Generic.HashSet[uint32]]::new()
            [void]$ids.Add([uint32]$proc.Id)
            do {
                $count = $ids.Count
                foreach ($row in $rows) {
                    if ($ids.Contains([uint32]$row.CreatingProcessID)) {
                        [void]$ids.Add([uint32]$row.IDProcess)
                    }
                }
            } until ($count -eq $ids.Count)

            $tree = $rows | Where-Object { $ids.Contains([uint32]$_.IDProcess) }
            if ([uint32]$proc.Id -notin ($tree | ForEach-Object { [uint32]$_.IDProcess })) {
                throw 'Thiếu tiến trình gốc trong mẫu CIM'
            }
            $wsMiB = ($tree | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
            $pbMiB = ($tree | Measure-Object PrivateBytes -Sum).Sum / 1MB
            $wsSamples.Add([double]$wsMiB)
            $pbSamples.Add([double]$pbMiB)
        }

        $wsOrdered = $wsSamples | Sort-Object
        $pbOrdered = $pbSamples | Sort-Object
        $mid = [int][math]::Floor($wsOrdered.Count / 2)
        $wsMedian = if ($wsOrdered.Count % 2 -eq 0) { ($wsOrdered[$mid - 1] + $wsOrdered[$mid]) / 2.0 } else { $wsOrdered[$mid] }
        $pbMedian = if ($pbOrdered.Count % 2 -eq 0) { ($pbOrdered[$mid - 1] + $pbOrdered[$mid]) / 2.0 } else { $pbOrdered[$mid] }

        [pscustomobject]@{
            Run                  = $run
            SamplesCount         = $wsSamples.Count
            WorkingSetMedianMiB  = [math]::Round($wsMedian, 3)
            WorkingSetPeakMiB    = [math]::Round(($wsOrdered[-1]), 3)
            WorkingSetFinalMiB   = [math]::Round(($wsSamples[-1]), 3)
            PrivateBytesMedianMiB = [math]::Round($pbMedian, 3)
            PrivateBytesPeakMiB   = [math]::Round(($pbOrdered[-1]), 3)
            CPUSeconds           = [math]::Round($proc.CPU, 3)
            WorkingSetSamplesMiB = ($wsSamples | ForEach-Object { [math]::Round($_, 3) }) -join ', '
        } | Format-List
    }
    finally {
        if (!$proc.HasExited) {
            [void]$proc.CloseMainWindow()
            if (!$proc.WaitForExit(5000)) {
                Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
                throw 'Không thoát bình thường trong 5 giây'
            }
        }
        $proc.Dispose()
    }
}

Start-Sleep -Milliseconds 500
$lingering = Get-Process -Name 'otherwise' -ErrorAction SilentlyContinue
if ($lingering) {
    throw "Còn $($lingering.Count) tiến trình otherwise sau khi thoát"
}
Write-Output 'LingeringProcesses=0'
