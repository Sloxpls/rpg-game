param(
    [Parameter(Mandatory)][string]$Source,
    [string]$Model = 'spitfire_340',
    [string]$Root = 'John Deere Spitfire 340',
    [string]$Blender = 'blender'
)
$ErrorActionPreference = 'Stop'
if ($Blender -eq 'blender' -and !(Get-Command blender -ErrorAction SilentlyContinue)) {
    $Blender = (Get-ChildItem "$env:ProgramFiles\Blender Foundation\Blender *\blender.exe" |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1).FullName
}
$sourcePath = (Resolve-Path -LiteralPath $Source).Path
& $Blender --background --factory-startup --disable-autoexec $sourcePath --python-exit-code 1 --python "$PSScriptRoot/export-sled.py" -- $Model $Root
if ($LASTEXITCODE -ne 0) { throw "Blender export failed ($LASTEXITCODE)" }
