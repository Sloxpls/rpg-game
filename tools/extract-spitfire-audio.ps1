
# ============================================================
# Spitfire 340 - Audio Extraction
# Project: rpg-game
# Branch: feature/spitfire-engine-audio
# ============================================================

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$Temp = Join-Path $env:TEMP "spitfire-audio"
$Output = Join-Path $Root "assets\audio\snowmobile"

$Sources = @{
    source1 = "https://youtu.be/ImBTFZLv7_w"
    source2 = "https://www.youtube.com/watch?v=-I7yVpqef58"
}

# Start times and durations in seconds
$Clips = @(
    @{
        Source = "source1"
        Start = 291
        Duration = 3
        Name = "spitfire_start.wav"
    }
    @{
        Source = "source1"
        Start = 293
        Duration = 3
        Name = "spitfire_idle.wav"
    }
    @{
        Source = "source2"
        Start = 58
        Duration = 3
        Name = "spitfire_mid.wav"
    }
    @{
        Source = "source2"
        Start = 21
        Duration = 3
        Name = "spitfire_full_1.wav"
    }
    @{
        Source = "source2"
        Start = 89
        Duration = 6
        Name = "spitfire_full_2.wav"
    }
)

Write-Host "`n=== SPITFIRE AUDIO EXTRACTOR ===" -ForegroundColor Cyan

# Check dependencies
foreach ($tool in @("ffmpeg", "yt-dlp")) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "$tool saknas. Installera verktyget först."
    }
}

# Create directories
New-Item -ItemType Directory -Force $Temp | Out-Null
New-Item -ItemType Directory -Force $Output | Out-Null

# Download sources
$Downloaded = @{}

foreach ($source in $Sources.Keys) {

    Write-Host "`nDownloading $source..." -ForegroundColor Yellow

    $prefix = Join-Path $Temp $source

    # Remove old download for this source
    Get-ChildItem $Temp -File -ErrorAction SilentlyContinue |
        Where-Object { $_.BaseName -eq $source } |
        Remove-Item -Force

    & yt-dlp `
        --no-playlist `
        -f "bestaudio/best" `
        -o "$prefix.%(ext)s" `
        $Sources[$source]

    if ($LASTEXITCODE -ne 0) {
        throw "Download failed: $source"
    }

    $file = Get-ChildItem $Temp -File |
        Where-Object { $_.BaseName -eq $source } |
        Select-Object -First 1

    if (-not $file) {
        throw "Could not locate downloaded file: $source"
    }

    $Downloaded[$source] = $file.FullName

    Write-Host "Downloaded: $($file.Name)" -ForegroundColor Green
}

# Extract clips
foreach ($clip in $Clips) {

    $input = $Downloaded[$clip.Source]
    $destination = Join-Path $Output $clip.Name

    Write-Host "`nExtracting $($clip.Name)..." -ForegroundColor Yellow

    & ffmpeg `
        -hide_banner `
        -y `
        -ss $clip.Start `
        -i $input `
        -t $clip.Duration `
        -vn `
        -ac 2 `
        -ar 48000 `
        -c:a pcm_s16le `
        $destination

    if ($LASTEXITCODE -ne 0) {
        throw "FFmpeg failed: $($clip.Name)"
    }

    Write-Host "Created: $destination" -ForegroundColor Green
}

Write-Host "`n=== EXTRACTION COMPLETE ===" -ForegroundColor Green

Get-ChildItem $Output -Filter "*.wav" |
    Select-Object Name,
        @{Name="Size MB";Expression={[math]::Round($_.Length / 1MB, 2)}} |
    Format-Table -AutoSize

Write-Host "Audio files saved in: $Output"
