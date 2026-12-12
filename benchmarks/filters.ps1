$ErrorActionPreference = 'Stop'
cargo build --locked --release --target x86_64-pc-windows-msvc -p otherwise-net --example filter_cost
if ($LASTEXITCODE) { throw 'Build failed' }
$info = [Diagnostics.ProcessStartInfo]::new()
$info.FileName = (Resolve-Path 'target/x86_64-pc-windows-msvc/release/examples/filter_cost.exe').Path
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardInput = $true
$info.RedirectStandardOutput = $true
foreach ($i in 1..3) {
    $proc = [Diagnostics.Process]::Start($info)
    try {
        if ($proc.StandardOutput.ReadLine() -ne 'baseline') { throw 'No baseline' }
        $before = $proc.PrivateMemorySize64
        $proc.StandardInput.WriteLine()
        $line = $proc.StandardOutput.ReadLine()
        if ($line -notmatch '^loaded_ms=(\d+)$') { throw 'Snapshot load failed' }
        $proc.Refresh()
        [pscustomobject]@{
            Run = $i
            Milliseconds = [int]$Matches[1]
            PrivateBytesDelta = $proc.PrivateMemorySize64 - $before
            PeakWorkingSet = $proc.PeakWorkingSet64
        }
    } finally {
        $proc.StandardInput.Close()
        $proc.WaitForExit()
        $proc.Dispose()
    }
}
