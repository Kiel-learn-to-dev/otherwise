$ErrorActionPreference = 'Stop'
$exe = Resolve-Path "$PSScriptRoot/../target/x86_64-pc-windows-msvc/release/otherwise.exe"
(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
foreach ($run in 1..3) {
    $proc = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    try {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $samples = foreach ($i in 1..12) {
            Start-Sleep -Milliseconds ([math]::Max(0, [int](5000*$i - $timer.ElapsedMilliseconds)))
            $proc.Refresh()
            if ($proc.HasExited -or !$proc.MainWindowHandle) { throw 'Không thấy cửa sổ' }
            $rows = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
            $ids = [Collections.Generic.HashSet[uint32]]::new()
            [void]$ids.Add($proc.Id)
            do {
                $count = $ids.Count
                foreach ($row in $rows) {
                    if ($ids.Contains($row.CreatingProcessID)) { [void]$ids.Add($row.IDProcess) }
                }
            } until ($count -eq $ids.Count)
            $tree = $rows | Where-Object { $ids.Contains($_.IDProcess) }
            if ($proc.Id -notin $tree.IDProcess) { throw 'Thiếu mẫu gốc' }
            ($tree | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
        }
        $ordered = $samples | Sort-Object
        [pscustomobject]@{
            Run = $run
            MedianMiB = ($ordered[5]+$ordered[6])/2
            PeakMiB = $ordered[-1]
            FinalMiB = $samples[-1]
            CPUSeconds = $proc.CPU
            Samples = $samples -join ', '
        } | Format-List
    } finally {
        if (!$proc.HasExited) {
            [void]$proc.CloseMainWindow()
            if (!$proc.WaitForExit(5000)) { throw 'Không thoát bình thường' }
        }
        $proc.Dispose()
    }
}
