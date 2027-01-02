# Run from the repository root. Read Cargo's resolved package names so aliases cannot hide edges.
param([switch]$TestHeadless)

$ErrorActionPreference = 'Stop'
$metadata = cargo metadata --format-version 1 --no-deps --locked
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
$workspace = $metadata | ConvertFrom-Json
$packages = $workspace.packages
$class = @{}
foreach ($package in $packages) {
    $path = [IO.Path]::GetRelativePath($workspace.workspace_root, $package.manifest_path).Replace('\', '/')
    $class[$package.name] = switch -Regex ($path) {
        '^engine/[^/]+/Cargo.toml$' { 'engine'; break }
        '^sandbox/game_app/Cargo.toml$' {
            if ($package.name -ne 'game_app') { throw "Unexpected sandbox entry point $($package.name)" }
            'sandbox-app'
            break
        }
        '^sandbox/[^/]+/Cargo.toml$' { 'sandbox'; break }
        '^games/[^/]+/Cargo.toml$' { 'game'; break }
        '^shared/game_network/Cargo.toml$' { 'transport'; break }
        '^shared/game_sessions/Cargo.toml$' { 'sessions'; break }
        '^shared/game_desktop/Cargo.toml$' { 'desktop'; break }
        default { throw "Unclassified workspace package $($package.name) at $path" }
    }
}

function Assert-LocalDependency([string]$from, [string]$to) {
    $sourceGroup = $class[$from]
    $targetGroup = $class[$to]
    $allowed = switch ($sourceGroup) {
        'game' { $targetGroup -in 'engine', 'sessions', 'desktop' }
        'sandbox-app' { $targetGroup -in 'engine', 'sandbox', 'transport', 'sessions', 'desktop' }
        'desktop' { $targetGroup -in 'engine', 'sessions' }
        'sessions' { $to -in 'game_core', 'game_network' }
        'transport' { $false }
        default { $to -eq 'game_core' -and $targetGroup -eq 'engine' }
    }
    if (!$allowed) { throw "Forbidden local dependency $from -> $to" }
}

foreach ($package in $packages) {
    foreach ($dependency in $package.dependencies) {
        $from = $package.name
        $to = $dependency.name
        if ($to -eq 'avian3d' -and $from -ne 'game_physics') {
            throw "$from -> $to is forbidden. Only game_physics owns Avian."
        }
        if ($dependency.path) { Assert-LocalDependency $from $to }
    }
}

# Reusable code must not read the files of one game. Tests use the package's own fixtures folder.
# A folder below a game's root, which the game passes in, is fine in shared/.
$gamePath = '\.\./\.\./'
$ownFolder = '"(config|content|assets|saves)/'
if ('"../../config/window.ron"' -notmatch $gamePath -or '"config/a.ron"' -notmatch $ownFolder -or
    '"fixtures/window.ron"' -match $gamePath) { throw 'The game path rule is broken' }
$sources = Get-ChildItem engine, shared -Recurse -Filter *.rs
if (!$sources) { throw 'No engine sources found' }
$found = @($sources | Select-String -Pattern $gamePath)
$found += @(Get-ChildItem engine -Recurse -Filter *.rs | Select-String -Pattern $ownFolder)
if ($found) { throw "Engine or shared code reads a game's files - $found" }

# Exercise the same policy with forbidden edges without mutating Cargo manifests.
foreach ($edge in @(
    @('game_rpg', 'game_player'),
    @('game_snowmobile', 'game_rpg'),
    @('game_camera', 'game_snowmobile'),
    @('game_app', 'game_rpg'),
    @('game_rendering', 'game_world'),
    @('game_sessions', 'game_player'),
    @('game_core', 'game_sessions'),
    @('game_network', 'game_core'),
    @('game_desktop', 'game_player'),
    @('game_camera', 'game_desktop')
)) {
    $from, $to = $edge
    try {
        Assert-LocalDependency $from $to
        throw "Expected rejection for $from -> $to"
    } catch {
        if ($_.Exception.Message -ne "Forbidden local dependency $from -> $to") { throw }
    }
}

# A Bevy adapter belongs in game_sessions, including when a dependency pulls it in indirectly.
$transportTree = cargo tree --locked -p game_network --prefix none --edges normal
if ($LASTEXITCODE -ne 0) { throw 'Transport dependency check failed' }
if ($transportTree -match '^bevy(_[a-z0-9_]+)? ') { throw 'game_network must stay Bevy-free' }

# A full workspace build unifies Bevy features and can hide an accidental GPU dependency.
$games = @($packages.name | Where-Object { $class[$_] -eq 'game' } | Sort-Object)
$headlessWorkspace = @('--workspace', '--exclude', 'game_app', '--exclude', 'game_rendering', '--exclude', 'game_desktop')
foreach ($game in $games) { $headlessWorkspace += @('--exclude', $game) }

function Test-HeadlessSelection([string[]]$selection) {
    $tree = cargo tree --locked @selection --prefix none --edges normal,dev
    if ($LASTEXITCODE -ne 0) { throw "Cargo tree failed for $selection" }
    $unexpected = $tree | Where-Object { $_ -match '^(bevy_render|bevy_pbr|bevy_winit|wgpu|winit) ' }
    if ($unexpected) { throw "Graphics or window dependency in headless selection ($selection) - $unexpected" }
    if ($TestHeadless) {
        cargo test --locked @selection
        if ($LASTEXITCODE -ne 0) { throw "Headless tests failed for $selection" }
    }
}

Test-HeadlessSelection $headlessWorkspace
foreach ($game in $games) {
    Test-HeadlessSelection @('-p', $game, '--no-default-features')
}
Write-Output "Checked $($packages.Count) packages, ten forbidden edges and all headless selections."
