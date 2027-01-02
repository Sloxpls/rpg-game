<#
.SYNOPSIS
Measures the same drive in Winter Valley and compares it with an earlier measurement.
.DESCRIPTION
Needs a graphics card. Close other programs first. Use -Record before a change, and run it without
-Record afterwards. References stay in target/performance, because they only fit this computer.
.PARAMETER Record
Keep this measurement as the reference.
.PARAMETER Variant
Change one setting, such as no-culling, and compare it with the shipped game. See docs/PERFORMANCE.md.
#>
param(
    [switch]$Record,
    [string]$Variant = '',
    [ValidatePattern('^\d+x\d+$')][string]$Size = '3440x1440',
    [ValidateRange(1, 20)][int]$Runs = 3
)
$ErrorActionPreference = 'Stop'
if ($Record -and $Variant) { throw 'Record the reference without a variant.' }
# A change counts only when it is larger than both, because small values vary more.
$limits = @{ ms = @(0.10, 0.3); s = @(0.25, 0.5); mib = @(0.10, 50); draws = @(0.05, 5); calls = @(0.05, 2); triangles = @(0.05, 1000); visible = @(0.05, 5) }
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $folder = 'target/performance'
    $reference = Join-Path $folder "reference-$Size.json"
    if (!$Record -and !(Test-Path -LiteralPath $reference)) { throw "Run with -Record first. Missing $reference" }
    cargo test --release --locked -p game_app --bin game_app --no-run
    if ($LASTEXITCODE) { throw 'Build failed' }
    $env:RPG_PERF_SIZE = $Size
    $env:RPG_PERF_VARIANT = $Variant
    $samples = [ordered]@{}
    foreach ($run in 1..$Runs) {
        $lines = cargo test --release --locked -p game_app --bin game_app performance_route -- --ignored --nocapture 2>$null
        $failed = $LASTEXITCODE
        $found = @($lines | Select-String '^PERF (\S+) (\S+)$')
        if ($failed -or !$found) { throw "Run $run failed. Run the test performance_route by itself to see why." }
        foreach ($match in $found) {
            $key, $value = $match.Matches[0].Groups[1, 2].Value
            if (!$samples.Contains($key)) { $samples[$key] = @() }
            $samples[$key] += [double]::Parse($value, [cultureinfo]::InvariantCulture)
        }
    }
    $now = [ordered]@{}
    foreach ($key in $samples.Keys) {
        $sorted = @($samples[$key] | Sort-Object)
        $now[$key] = $sorted[[math]::Floor(($sorted.Count - 1) / 2)]
    }
    New-Item -ItemType Directory -Force $folder | Out-Null
    if ($Record) {
        $now | ConvertTo-Json | Set-Content -LiteralPath $reference
        [pscustomobject]$now | Format-List
        Write-Output "Recorded the middle of $Runs runs in $reference"
        return
    }
    $old = Get-Content -Raw -LiteralPath $reference | ConvertFrom-Json -AsHashtable
    $worse = @()
    $rows = foreach ($key in $now.Keys) {
        if (!$old.ContainsKey($key)) { continue }
        $change = $now[$key] - $old[$key]
        $limit = $limits[($key -split '[._]')[-1]]
        # One slow frame is often another program, so the worst one is shown and not judged.
        $slower = $limit -and $key -notlike '*worst*' -and $change -gt $limit[1] -and $change -gt $old[$key] * $limit[0]
        if ($slower) { $worse += $key }
        [pscustomobject]@{ Value = $key; Before = $old[$key]; Now = $now[$key]; Change = [math]::Round($change, 3); Result = $(if ($slower) { 'WORSE' } else { '' }) }
    }
    $rows | Format-Table -AutoSize
    if ($Variant) { return }
    if ($worse) { throw "Worse than the reference: $($worse -join ', ')" }
    Write-Output "No value is clearly worse than the reference."
} finally {
    Remove-Item Env:RPG_PERF_SIZE, Env:RPG_PERF_VARIANT -ErrorAction SilentlyContinue
    Pop-Location
}
