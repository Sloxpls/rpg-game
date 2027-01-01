# Copy the rpg-* skills from tools/codex/skills to the Codex and Claude Code folders.
# With -Check, change nothing and fail if a copy is missing, different or unexpected.
param([switch]$Check)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$targets = '.agents/skills', '.claude/skills'

function Get-SkillFiles([string]$root) {
    $files = @{}
    if (!(Test-Path -LiteralPath $root)) { return $files }
    $base = (Resolve-Path -LiteralPath $root).ProviderPath
    foreach ($skill in Get-ChildItem -LiteralPath $base -Directory -Filter 'rpg-*') {
        foreach ($file in Get-ChildItem -LiteralPath $skill.FullName -File -Recurse) {
            $name = $file.FullName.Substring($base.Length + 1).Replace('\', '/')
            $files[$name] = (Get-FileHash -LiteralPath $file.FullName).Hash
        }
    }
    $files
}

$sourceRoot = Join-Path $repo 'tools/codex/skills'
$source = Get-SkillFiles $sourceRoot
if ($source.Count -eq 0) { throw 'No rpg-* skills found in tools/codex/skills' }

$problems = @()
foreach ($target in $targets) {
    $targetRoot = Join-Path $repo $target
    $copy = Get-SkillFiles $targetRoot
    foreach ($name in $source.Keys | Sort-Object) {
        if ($copy[$name] -eq $source[$name]) { continue }
        if ($Check) {
            $problems += "$target/$name is missing or differs from tools/codex/skills"
            continue
        }
        $destination = Join-Path $targetRoot $name
        [IO.Directory]::CreateDirectory((Split-Path $destination)) | Out-Null
        Copy-Item -LiteralPath (Join-Path $sourceRoot $name) -Destination $destination -Force
        Write-Output "Updated $target/$name"
    }
    # Report extra files instead of deleting them, in case they hold unsaved work.
    foreach ($name in $copy.Keys | Sort-Object) {
        if (!$source.ContainsKey($name)) { $problems += "$target/$name has no source in tools/codex/skills" }
    }
}
if ($problems) { throw "Skill copies need attention. Edit tools/codex/skills, then run ./tools/sync-skills.ps1.`n$($problems -join "`n")" }
Write-Output "Checked $($source.Count) skill files in $($targets.Count) copies."
