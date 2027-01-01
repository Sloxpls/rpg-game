[CmdletBinding()]
param(
    [string]$FFmpeg = 'ffmpeg',
    [string]$Python = 'python'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command $FFmpeg -ErrorAction SilentlyContinue)) {
    throw 'FFmpeg not found. Pass -FFmpeg with the path to ffmpeg.exe.'
}
if (-not (Get-Command $Python -ErrorAction SilentlyContinue)) {
    throw 'Python not found. Pass -Python with the path to python.exe (NumPy required).'
}
# Always process originals; never feed previously tuned PCM back into the pipeline.
& $Python (Join-Path $PSScriptRoot 'process_spitfire_audio.py') --root $root --ffmpeg $FFmpeg
if ($LASTEXITCODE -ne 0) { throw 'Audio processing or continuity verification failed.' }
