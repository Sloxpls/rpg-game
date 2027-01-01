# Run from the repository root. Read Cargo's resolved package names so aliases cannot hide edges.
$ErrorActionPreference = 'Stop'
$metadata = cargo metadata --format-version 1 --no-deps --locked
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed' }
$packages = ($metadata | ConvertFrom-Json).packages
foreach ($package in $packages) {
    foreach ($dependency in $package.dependencies) {
        $from = $package.name
        $to = $dependency.name
        if ($to -eq 'avian3d' -and $from -ne 'game_physics') {
            throw "$from -> $to is forbidden. Only game_physics owns Avian."
        }
        if ($dependency.path -and $from -ne 'game_app' -and $to -ne 'game_core') {
            throw "$from -> $to is forbidden. Share data through game_core or compose plugins in game_app."
        }
    }
}

# A full workspace build unifies Bevy features and can hide an accidental GPU dependency.
$tree = cargo tree --locked --workspace --exclude game_app --exclude game_rendering --prefix none --edges normal,dev
if ($LASTEXITCODE -ne 0) { throw 'Cargo tree failed' }
$unexpected = $tree | Where-Object { $_ -match '^(bevy_render|bevy_pbr|bevy_winit|wgpu|winit) ' }
if ($unexpected) { throw "Graphics or window dependency in headless modules: $unexpected" }
Write-Output "Checked $($packages.Count) packages. Module boundaries and headless dependency tree passed."
