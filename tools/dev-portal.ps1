# The UI starts this same script as a worker so Cargo never blocks its window.
param(
    [ValidateSet('game_app', 'game_rpg', 'game_snowmobile')][string]$Game,
    [ValidateSet('singleplayer', 'host', 'join')][string]$Mode = 'singleplayer'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$localCache = Join-Path $root 'target/cargo-home'
if (!$env:CARGO_HOME -and (Test-Path -LiteralPath (Join-Path $localCache 'registry'))) {
    $env:CARGO_HOME = $localCache
}

if ($Game) {
    Push-Location $root
    try {
        cargo build --profile play --locked -p $Game
        if ($LASTEXITCODE) { throw "Build failed for $Game" }
        $metadata = cargo metadata --no-deps --format-version 1 --locked
        if ($LASTEXITCODE) { throw 'Could not locate build output' }
        $folder = Join-Path ($metadata | ConvertFrom-Json).target_directory 'play'
        $original = Join-Path $folder "$Game.exe"
        $copy = Join-Path $folder "$Game-portal-$([guid]::NewGuid().ToString('N')).exe"
        Copy-Item -LiteralPath $original -Destination $copy
        try {
            # Each session gets its own executable so Host and Join can run on one PC.
            & $copy "--$Mode"
            if ($LASTEXITCODE) { throw "$Game exited with code $LASTEXITCODE" }
        } finally {
            Remove-Item -LiteralPath $copy
        }
    } finally { Pop-Location }
    return
}

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()

$games = @(
    @{ Name = 'Winter Valley'; Package = 'game_app'; Detail = 'Sandbox · winter driving and walking co-op' },
    @{ Name = 'RPG Courtyard'; Package = 'game_rpg'; Detail = 'Prototype · courtyard walking and jumping' },
    @{ Name = 'Snowmobile Test Course'; Package = 'game_snowmobile'; Detail = 'Prototype · throttle, steering and braking' }
)
$logFolder = Join-Path $root 'target/dev-portal'
New-Item -Path $logFolder -ItemType Directory -Force | Out-Null
$runs = [Collections.Generic.List[object]]::new()

$form = [Windows.Forms.Form]::new()
$form.Text = 'Game Dev Portal'
$form.ClientSize = [Drawing.Size]::new(740, 330)
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.AutoScaleMode = 'Dpi'
$form.BackColor = [Drawing.ColorTranslator]::FromHtml('#101a29')
$form.ForeColor = [Drawing.Color]::White
$form.Font = [Drawing.Font]::new('Segoe UI', 10)

function Add-PortalLabel([string]$text, [int]$x, [int]$y, [int]$width, [int]$height, [int]$size) {
    $label = [Windows.Forms.Label]::new()
    $label.Text = $text
    $label.Location = [Drawing.Point]::new($x, $y)
    $label.Size = [Drawing.Size]::new($width, $height)
    $label.Font = [Drawing.Font]::new('Segoe UI', $size)
    $form.Controls.Add($label)
    return $label
}

function Add-PortalButton([string]$text, [int]$x, [int]$y, [int]$width, [string]$fill) {
    $button = [Windows.Forms.Button]::new()
    $button.Text = $text
    $button.Location = [Drawing.Point]::new($x, $y)
    $button.Size = [Drawing.Size]::new($width, 40)
    $button.FlatStyle = 'Flat'
    $button.FlatAppearance.BorderSize = 0
    $button.BackColor = [Drawing.ColorTranslator]::FromHtml($fill)
    $button.ForeColor = [Drawing.Color]::White
    $form.Controls.Add($button)
    return $button
}

$null = Add-PortalLabel 'Game Dev Portal' 24 20 430 44 24
$null = Add-PortalLabel 'Choose a game' 26 78 230 27 12
$picker = [Windows.Forms.ListBox]::new()
$picker.Location = [Drawing.Point]::new(26, 108)
$picker.Size = [Drawing.Size]::new(230, 137)
$picker.BackColor = [Drawing.ColorTranslator]::FromHtml('#19283b')
$picker.ForeColor = [Drawing.Color]::White
$picker.IntegralHeight = $false
foreach ($entry in $games) { [void]$picker.Items.Add($entry.Name) }
$form.Controls.Add($picker)
$heading = Add-PortalLabel '' 282 78 430 34 19
$description = Add-PortalLabel '' 284 115 430 28 10
$single = Add-PortalButton '&Singleplayer' 284 153 176 '#237161'
$multi = Add-PortalButton '&Multiplayer' 470 153 176 '#2a4c73'
$hostButton = Add-PortalButton '&Host private game' 284 204 176 '#2a4c73'
$joinButton = Add-PortalButton '&Join private game' 470 204 176 '#2a4c73'
$logs = Add-PortalButton 'Open &logs' 590 268 126 '#29394c'
$status = Add-PortalLabel 'The first build may take a few minutes.' 26 272 550 39 10
$hostButton.Visible = $false
$joinButton.Visible = $false

function Start-PortalGame([string]$selectedMode) {
    $entry = $games[$picker.SelectedIndex]
    $tag = "$($entry.Package)-$selectedMode-$([guid]::NewGuid().ToString('N'))"
    $out = Join-Path $logFolder "$tag.log"
    $err = Join-Path $logFolder "$tag-errors.log"
    try {
        $arguments = '-NoProfile -File "{0}" -Game {1} -Mode {2}' -f $PSCommandPath, $entry.Package, $selectedMode
        $process = Start-Process -FilePath (Join-Path $PSHOME 'pwsh.exe') -ArgumentList $arguments -WorkingDirectory $root -WindowStyle Hidden -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
        $label = "$($entry.Name) ($selectedMode)"
        $runs.Add(@{ Process = $process; Label = $label; Log = $err })
        $status.Text = "Building or running $label."
    } catch {
        $status.Text = "Could not start $($entry.Name). $($_.Exception.Message)"
    }
}

$picker.Add_SelectedIndexChanged({
    $entry = $games[$picker.SelectedIndex]
    $heading.Text = $entry.Name
    $description.Text = $entry.Detail
    $hostButton.Visible = $false
    $joinButton.Visible = $false
})
$single.Add_Click({ Start-PortalGame 'singleplayer' })
$multi.Add_Click({
    $hostButton.Visible = !$hostButton.Visible
    $joinButton.Visible = $hostButton.Visible
    if ($hostButton.Visible) { $hostButton.Focus() }
})
$hostButton.Add_Click({ Start-PortalGame 'host' })
$joinButton.Add_Click({ Start-PortalGame 'join' })
$logs.Add_Click({ Invoke-Item -LiteralPath $logFolder })
$timer = [Windows.Forms.Timer]::new()
$timer.Interval = 700
$timer.Add_Tick({
    for ($index = $runs.Count - 1; $index -ge 0; $index--) {
        $run = $runs[$index]
        if (!$run.Process.HasExited) { continue }
        $status.Text = if ($run.Process.ExitCode -eq 0) {
            "Closed $($run.Label)."
        } else {
            "$($run.Label) failed. See $(Split-Path -Leaf $run.Log) in logs."
        }
        $run.Process.Dispose()
        $runs.RemoveAt($index)
    }
})
$picker.SelectedIndex = 0
$timer.Start()
try { [void]$form.ShowDialog() }
finally {
    $timer.Dispose()
    $form.Dispose()
}
