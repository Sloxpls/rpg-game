"""Deterministic local-only PCM loop authoring. Requires NumPy and FFmpeg."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import wave
import numpy as np

RATE = 48000

def decode(path, ffmpeg):
    raw = subprocess.check_output([ffmpeg, '-v', 'error', '-i', str(path), '-f', 'f32le', '-ac', '2', '-ar', str(RATE), '-'])
    x = np.frombuffer(raw, '<f4').reshape(-1, 2).astype(np.float64)
    if len(x) < RATE or not np.isfinite(x).all():
        raise ValueError(f'Invalid or too short source: {path}')
    return x

def db(value):
    return float(20 * np.log10(max(float(value), 1e-12)))

def features(x):
    mono = x.mean(axis=1)
    n = 4800
    frames = np.array([mono[i:i+n] for i in range(0, len(mono)-n+1, 2400)])
    rms = np.sqrt(np.mean(frames**2, axis=1))
    spectrum = np.abs(np.fft.rfft(frames * np.hanning(n), axis=1))**2
    frequencies = np.fft.rfftfreq(n, 1/RATE)
    band = (frequencies >= 50) & (frequencies <= 2000)
    spectrum = spectrum[:, band]
    spectrum /= np.maximum(spectrum.sum(axis=1, keepdims=True), 1e-20)
    centroid = spectrum @ frequencies[band]
    flux = np.mean(np.abs(np.diff(spectrum, axis=0))) if len(spectrum) > 1 else 0
    # Relative envelope and spectral movement; no preference for loud sections.
    score = np.std(np.log(np.maximum(rms, 1e-8))) + np.std(np.log(np.maximum(centroid, 1))) + flux * 20
    return float(score), rms, centroid

def select_loop(x, skip):
    length = int(1.5 * RATE)
    candidates = []
    for start in range(int(skip * RATE), len(x)-length+1, 2400):
        score, _, _ = features(x[start:start+length])
        candidates.append((score, start))
    if not candidates:
        raise ValueError('No sustained candidate after excluded startup material')
    score, start = min(candidates)
    segment = x[start:start+length].copy()
    fade = 5760  # 120 ms: enough to blend several firing cycles.
    head = segment[:fade]
    # Align both stereo channels together, preserving their phase relationship.
    # Search the end within 80 ms, then compare the entire overlap, not one zero crossing.
    best = None
    for end in range(length-3840, length+1, 8):
        tail = segment[end-fade:end]
        correlation = float(np.sum(head * tail) / max(np.linalg.norm(head) * np.linalg.norm(tail), 1e-20))
        item = (correlation, end)
        if best is None or item > best:
            best = item
    correlation, end = best
    y = segment[fade:end].copy()
    w = (0.5 - 0.5 * np.cos(np.linspace(0, np.pi, fade)))[:, None]
    # Correlation-aware power compensation avoids a dip without doubling coherent waves.
    compensation = np.sqrt((1-w)**2 + w*w + 2 * max(correlation, 0) * w*(1-w))
    y[-fade:] = (segment[end-fade:end] * (1-w) + head*w) / compensation
    return y, dict(start_seconds=start/RATE, end_seconds=(start+end)/RATE,
                   stability_score=score, overlap_seconds=fade/RATE, overlap_correlation=correlation)

def metrics(x):
    score, rms, centroid = features(x)
    delta = np.diff(x, axis=0)
    seam = np.abs(x[0]-x[-1])
    return dict(duration_seconds=len(x)/RATE, rms_dbfs=db(np.sqrt(np.mean(x*x))),
                peak_dbfs=db(np.max(np.abs(x))), dc_offset=x.mean(axis=0).tolist(),
                stability_score=score, centroid_mean_hz=float(centroid.mean()),
                centroid_std_hz=float(centroid.std()), envelope_db_std=float(np.std(20*np.log10(np.maximum(rms, 1e-12)))),
                seam_step_peak=float(seam.max()), seam_step_dbfs=db(seam.max()),
                seam_to_internal_p99=float(seam.max()/max(np.quantile(np.abs(delta), .99), 1e-12)))

def loudness(path, ffmpeg):
    result = subprocess.run([ffmpeg, '-hide_banner', '-nostats', '-i', str(path), '-af', 'ebur128=peak=true', '-f', 'null', '-'], capture_output=True, text=True, check=True)
    summary = result.stderr.rsplit('Summary:', 1)[-1]
    values = re.findall(r'I:\s+(-?[\d.]+) LUFS', summary)
    return float(values[-1]) if values else None

def write_wav(path, x):
    if np.max(np.abs(x)) >= 1:
        raise ValueError('Processing would clip; adjust explicit gain')
    pcm = np.rint(x * 32767).astype('<i2')
    with wave.open(str(path), 'wb') as stream:
        stream.setnchannels(2)
        stream.setsampwidth(2)
        stream.setframerate(RATE)
        stream.writeframes(pcm.tobytes())
    return pcm.astype(np.float64)/32768

def waveform_svg(path, original, processed):
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="320" viewBox="0 0 1000 320"><rect width="1000" height="320" fill="white"/>']
    for row, (label, x) in enumerate([('Original waveform envelope', original), ('Processed waveform envelope', processed)]):
        lines.append(f'<text x="10" y="{20+row*155}" font-size="16">{label}</text>')
        for i, block in enumerate(np.array_split(x, 950)):
            peak = np.max(np.abs(block)) * 60
            center = 85 + row*155
            lines.append(f'<path d="M {25+i} {center-peak:.2f} V {center+peak:.2f}" stroke="#16657b"/>')
    lines.append('</svg>')
    path.write_text('\n'.join(lines), encoding='utf-8')

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--ffmpeg', required=True)
    parser.add_argument('--root', type=Path, required=True)
    args = parser.parse_args()
    source = args.root/'assets/audio/snowmobile'
    output = args.root/'assets/audio/spitfire_tuned'
    output.mkdir(parents=True, exist_ok=True)
    report = {'sample_rate': RATE, 'format': 'stereo PCM16', 'files': {}}
    for name, gain in [('start', -10), ('idle', -8), ('mid', -3), ('full_1', -1), ('full_2', -1)]:
        filename = f'spitfire_{name}.wav'
        original = decode(source/filename, args.ffmpeg)
        x = original - original.mean(axis=0)
        if name == 'start':
            y, selection = x.copy(), None
            # De-click only the exterior, preserving the complete startup recording.
            n = 240
            y[:n] *= np.linspace(0, 1, n)[:, None]
            y[-n:] *= np.linspace(1, 0, n)[:, None]
        else:
            # Original extraction overlaps the startup's last second. Exclude it.
            y, selection = select_loop(x, 1.05 if name == 'idle' else 0)
        y *= 10**(gain/20)
        quantized = write_wav(output/filename, y)
        before, after = metrics(original), metrics(quantized)
        before['integrated_lufs'] = loudness(source/filename, args.ffmpeg)
        after['integrated_lufs'] = loudness(output/filename, args.ffmpeg)
        if name != 'start':
            # The wrap must be no larger than ordinary sample steps in the recording.
            if after['seam_to_internal_p99'] > 1.5:
                raise ValueError(f'{name}: failed seam continuity check: {after}')
            repeated = np.tile(quantized, (8, 1))
            for i in range(1, 8):
                np.testing.assert_array_equal(repeated[i*len(quantized)], quantized[0])
        waveform_svg(output/f'{name}-waveform.svg', original, quantized)
        report['files'][name] = dict(gain_db=gain, selection=selection, original=before, processed=after,
            source_sha256=hashlib.sha256((source/filename).read_bytes()).hexdigest(),
            output_sha256=hashlib.sha256((output/filename).read_bytes()).hexdigest())
    # Verify the suspected source overlap numerically; alignment is known from extraction.
    startup = decode(source/'spitfire_start.wav', args.ffmpeg)
    idle = decode(source/'spitfire_idle.wav', args.ffmpeg)
    report['startup_idle_overlap_correlation'] = float(np.corrcoef(startup[-RATE:].ravel(), idle[:RATE].ravel())[0, 1])
    (output/'analysis.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(report, indent=2))

if __name__ == '__main__':
    main()
