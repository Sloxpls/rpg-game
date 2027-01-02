# Keep Cargo's executable replaceable while a desktop session is running.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    # The same download folder as the portal. Switching between two makes Cargo rebuild everything.
    $localCache = Join-Path $PWD 'target/cargo-home'
    if (!$env:CARGO_HOME -and (Test-Path -LiteralPath (Join-Path $localCache 'registry'))) {
        $env:CARGO_HOME = $localCache
    }
    cargo build --profile play --locked -p game_app
    if ($LASTEXITCODE) { throw 'Build failed' }
    $target = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).target_directory
    if ($LASTEXITCODE -or !$target) { throw 'Missing Cargo target directory' }
    $copy = Join-Path $target "play/game-session-$([guid]::NewGuid()).exe"
    Copy-Item -LiteralPath (Join-Path $target 'play/game_app.exe') -Destination $copy
    try { & $copy
        if ($LASTEXITCODE) { throw "Game exited with code $LASTEXITCODE" }
    } finally { Remove-Item -LiteralPath $copy }
} finally { Pop-Location }
