# Compare deterministic GPU captures on the same renderer, driver and build profile.
param([Parameter(Mandatory)][string]$Baseline, [switch]$Record)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$baselinePath = [IO.Path]::GetFullPath($Baseline)
if ($Record -and (Test-Path -LiteralPath $baselinePath)) { throw 'Choose a new baseline directory' }
if (!$Record -and !(Test-Path -LiteralPath $baselinePath -PathType Container)) { throw 'Missing baseline' }
Push-Location $root
try {
    $start = [DateTime]::UtcNow
    cargo run --locked -p game_app --example camera_framing
    if ($LASTEXITCODE) { throw 'Framing run failed' }
    $captures = foreach ($width in 2560,3440) {
        foreach ($preset in 'default','overview','close') {
            $file = Get-Item -LiteralPath "target/framing-$width-$preset.png"
            if ($file.LastWriteTimeUtc -lt $start -or !$file.Length) { throw "Stale capture $file" }
            $file
        }
    }
    if ($Record) {
        New-Item -ItemType Directory -Path $baselinePath | Out-Null
        foreach ($file in $captures) { Copy-Item -LiteralPath $file.FullName -Destination $baselinePath }
    } else {
        $changed = foreach ($file in $captures) {
            $old = Join-Path $baselinePath $file.Name
            if ($old -eq $file.FullName) { throw 'Baseline must be separate from target captures' }
            if ((Get-FileHash -LiteralPath $old).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) { $file.Name }
        }
        if ($changed) { throw "PNG differences: $($changed -join ', ')" }
        Write-Output 'All six framing captures match.'
    }
} finally { Pop-Location }
