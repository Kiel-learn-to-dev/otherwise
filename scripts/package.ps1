$ErrorActionPreference = 'Stop'

$root = Resolve-Path "$PSScriptRoot/.."
Set-Location -LiteralPath $root

cargo build --release --locked --workspace --target x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw "Release build failed with exit code $LASTEXITCODE" }

$exe = Join-Path $root 'target\x86_64-pc-windows-msvc\release\otherwise.exe'
if (!(Test-Path -LiteralPath $exe)) { throw "Missing release binary: $exe" }

$stage = Join-Path $root 'dist\otherwise-win64'
if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item -LiteralPath $exe -Destination (Join-Path $stage 'otherwise.exe')

$filtersSrc = Join-Path $root 'filters-local'
if (Test-Path -LiteralPath $filtersSrc) {
    $filtersDst = Join-Path $stage 'filters-local'
    New-Item -ItemType Directory -Path $filtersDst -Force | Out-Null
    Get-ChildItem -LiteralPath $filtersSrc -File | Where-Object { $_.Extension -in '.txt', '.sha256', '.json' } | ForEach-Object {
        Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $filtersDst $_.Name)
    }
}

$metaJson = cargo metadata --locked --offline --filter-platform x86_64-pc-windows-msvc --format-version 1
if ($LASTEXITCODE -ne 0) { throw "cargo metadata failed with exit code $LASTEXITCODE" }
$meta = $metaJson | ConvertFrom-Json

$notices = [Collections.Generic.List[string]]::new()
$notices.Add('Otherwise Browser — Third-Party Notices')
$notices.Add('======================================')
$notices.Add('')
foreach ($pkg in ($meta.packages | Sort-Object name, version)) {
    if ($pkg.source) {
        $lic = if ($pkg.license) { $pkg.license } elseif ($pkg.license_file) { $pkg.license_file } else { 'See repository' }
        $notices.Add("$($pkg.name) $($pkg.version) — $lic")
    }
}
Set-Content -LiteralPath (Join-Path $stage 'THIRD_PARTY_NOTICES.txt') -Value $notices -Encoding UTF8

$commit = (git rev-parse --short HEAD).Trim()
$stagedExe = Join-Path $stage 'otherwise.exe'
$exeHash = (Get-FileHash -LiteralPath $stagedExe -Algorithm SHA256).Hash

$manifest = [ordered]@{
    product    = 'otherwise'
    version    = '0.1.0'
    target     = 'x86_64-pc-windows-msvc'
    commit     = $commit
    built_utc  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    sha256     = $exeHash
}
$manifest | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $stage 'manifest.json') -Encoding UTF8

$sumLines = [Collections.Generic.List[string]]::new()
Get-ChildItem -LiteralPath $stage -Recurse -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | Sort-Object FullName | ForEach-Object {
    $rel = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
    $h = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
    $sumLines.Add("$h  $rel")
}
Set-Content -LiteralPath (Join-Path $stage 'SHA256SUMS.txt') -Value $sumLines -Encoding UTF8

# Verification: ensure no PDB or secret artifacts, and verify staged checksums.
$forbidden = Get-ChildItem -LiteralPath $stage -Recurse -File | Where-Object {
    $_.Extension -in '.pdb', '.key', '.pem', '.pfx' -or $_.Name -eq 'state.bin'
}
if ($forbidden) {
    throw "Unexpected sensitive or debug artifact in stage: $($forbidden.FullName -join ', ')"
}

foreach ($line in (Get-Content -LiteralPath (Join-Path $stage 'SHA256SUMS.txt'))) {
    $parts = $line -split '\s{2}', 2
    $expected = $parts[0]
    $file = Join-Path $stage ($parts[1].Replace('/', '\'))
    $actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    if ($actual -ne $expected) {
        throw "Checksum mismatch for $($parts[1])"
    }
}

Write-Output "Packaged: $stage"
Write-Output "SHA256(otherwise.exe)=$exeHash"
