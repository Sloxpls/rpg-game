# List asset files that no code, setting or other asset names. Nothing is deleted.
# Missing files are found by the games themselves, see docs/ASSET_PIPELINE.md.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    # Kept on purpose although no game loads them. A pattern that matches nothing is an error.
    $kept = [ordered]@{
        'assets/audio/snowmobile/*'        = 'originals for process-spitfire-audio.ps1'
        'assets/audio/spitfire_tuned/*.json' = 'report of process-spitfire-audio.ps1'
        'assets/audio/spitfire_tuned/*.svg'  = 'report of process-spitfire-audio.ps1'
        'assets/audio/processed/*'         = 'older sounds, waiting for a decision by the owner'
    }
    # Git knows files that belong to the project, also new ones that are not committed yet.
    $files = @(git ls-files --cached --others --exclude-standard | Where-Object { Test-Path -LiteralPath $_ })
    if ($LASTEXITCODE -or !$files) { throw 'Cannot list the files' }
    $text = @{}
    foreach ($file in $files -match '\.(rs|ron|wgsl|wesl)$') { $text[$file] = Get-Content -Raw -LiteralPath $file }
    $unused = @()
    $matched = @{}
    foreach ($asset in $files -match '^(assets|games/[^/]+/assets)/') {
        $pattern = $kept.Keys | Where-Object { $asset -like $_ } | Select-Object -First 1
        if ($pattern) { $matched[$pattern] = $true; continue }
        $inside = $asset -replace '^(games/[^/]+/)?assets/(shared/)?', ''
        $names = @('"' + $inside + '"')
        # These are named by their ID alone.
        if ($inside -match '^(models|materials|textures)/') { $names += '"' + [IO.Path]::GetFileNameWithoutExtension($asset) + '"' }
        # A game's own file only counts when that game uses it. Shared ones serve everybody.
        $users = if ($asset -match '^(games/[^/]+)/') { $text.Keys -like "$($Matches[1])/*" } else { $text.Keys }
        $found = $users | Where-Object { $user = $_; $user -ne $asset -and ($names | Where-Object { $text[$user].Contains($_) }) } | Select-Object -First 1
        if (!$found) { $unused += $asset }
    }
    $problems = @($unused | ForEach-Object { "unused: $_" }) + @($kept.Keys | Where-Object { !$matched[$_] } | ForEach-Object { "nothing left to keep: $_" })
    if ($problems) { throw ($problems -join "`n") }
    "All assets are used. Kept on purpose: $($kept.Count) groups."
}
finally {
    Pop-Location
}
