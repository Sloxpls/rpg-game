# Run from a local PowerShell window. Existing customized files are preserved.
[CmdletBinding(SupportsShouldProcess)]
param()
$ErrorActionPreference = 'Stop'
$repo = Split-Path (Split-Path $PSScriptRoot)
$files = [ordered]@{ 'config.toml' = '.codex/config.toml' }
$skills = @(Get-ChildItem "$PSScriptRoot/skills" -Directory -Filter 'rpg-*')
if ($skills.Count -ne 7) { throw 'Expected seven RPG skills' }
foreach ($skill in $skills) {
    $name = $skill.Name
    $source = "skills/$name/SKILL.md"
    $body = Get-Content (Join-Path $PSScriptRoot $source) -Raw
    if ($body -notmatch "^---\r?\nname: $name\r?\ndescription: [^\r\n]+\r?\n---\r?\n") {
        throw "Invalid metadata in $source"
    }
    $files[$source] = ".agents/$source"
}
$pending = foreach ($entry in $files.GetEnumerator()) {
    $src = Join-Path $PSScriptRoot $entry.Key
    $dest = Join-Path $repo $entry.Value
    if (Test-Path -LiteralPath $dest) {
        if ((Get-FileHash $src).Hash -ne (Get-FileHash $dest).Hash) {
            throw "Existing file differs. Review $src and $dest before merging."
        }
        continue
    }
    [pscustomobject]@{Source=$src; Destination=$dest}
}
foreach ($item in $pending) {
    if ($PSCmdlet.ShouldProcess($item.Destination, 'Install')) {
        [IO.Directory]::CreateDirectory((Split-Path $item.Destination)) | Out-Null
        [IO.File]::Copy($item.Source, $item.Destination, $false)
        if ((Get-FileHash $item.Source).Hash -ne (Get-FileHash $item.Destination).Hash) {
            throw "Copy failed verification for $($item.Destination)"
        }
    }
}
