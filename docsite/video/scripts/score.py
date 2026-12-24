"""Synthesizes the music and sound effects, ducks the music under the narration, and levels both.

Usage: python scripts/score.py   (after narrate.py; needs numpy, scipy, soundfile, and ffmpeg)
Writes public/bed.wav, public/grain.png, and a leveled public/narration.wav.
"""

import json
import re
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy.signal import butter, sosfilt, sosfiltfilt

ROOT = Path(__file__).resolve().parent.parent
RATE = 48000
random = np.random.default_rng(7)
timeline = json.loads((ROOT / "src/generated/timeline.json").read_text())
lines = {name: span[0] for name, span in timeline["lines"].items()}
N = int(timeline["duration"] * RATE)
music = np.zeros((N, 2))
effects = np.zeros((N, 2))


def add(target, sound, at, gain, pan=0.0):
    start = int(at * RATE)
    sound = sound[: max(0, N - start)]
    target[start : start + len(sound), 0] += sound * gain * np.sqrt((1 - pan) / 2)
    target[start : start + len(sound), 1] += sound * gain * np.sqrt((1 + pan) / 2)


def lowpass(x, hz, order=2):
    return sosfilt(butter(order, hz, fs=RATE, output="sos"), x)


def note(midi):
    return 440 * 2 ** ((midi - 69) / 12)


# Dsus2, Bm7, Gmaj7, A: eight seconds each.
CHORDS = [(38, 57, 62, 64, 69), (35, 57, 62, 66, 69), (31, 55, 59, 66, 69), (33, 57, 61, 64, 71)]
BAR = 8.0
seconds = np.arange(int((BAR + 3) * RATE)) / RATE
swell = np.clip(seconds / 2.5, 0, 1) * np.clip((BAR + 3 - seconds) / 3, 0, 1)
pads = []
for chord in CHORDS:
    sides = []
    for side in (-1, 1):
        pad = np.zeros_like(seconds)
        for i, midi in enumerate(chord):
            for detune in (-1.6, 1.1):
                f = note(midi) * 2 ** (detune * side / 1200 * 2)
                phase = random.random() * 6.28
                for harmonic, level in ((1, 1), (2, 0.28), (3, 0.1)):
                    pad += (0.9 if i == 0 else 0.5) * level * np.sin(2 * np.pi * f * harmonic * seconds + phase)
        sides.append(lowpass(pad, 1400) * swell)
    pads.append(np.stack(sides, 1))
for k in range(int(timeline["duration"] / BAR) + 1):
    start = int(k * BAR * RATE)
    piece = pads[k % 4][: max(0, N - start)]
    music[start : start + len(piece)] += piece * 0.035

ping = np.arange(int(1.6 * RATE)) / RATE
step = BAR / 16
for k in range(int(timeline["duration"] / step)):
    if k * step < 20 or k % 16 in (3, 7, 10, 15):
        continue
    chord = CHORDS[int(k * step / BAR) % 4]
    f = note(chord[1 + (k * 3) % 4] + (12 if k % 5 else 0))
    pluck = (np.sin(2 * np.pi * f * ping) + 0.25 * np.sin(4 * np.pi * f * ping)) * np.exp(-ping * 4.5) * np.clip(ping / 0.006, 0, 1)
    pan = 0.6 * np.sin(k * 1.7)
    add(music, pluck, k * step, 0.035, pan)
    add(music, pluck, k * step + step * 1.5, 0.012, -pan)


def whoosh(length=1.1):
    x = np.arange(int(length * RATE)) / RATE / length
    noise = random.standard_normal(len(x))
    band = lowpass(noise, 900, 4) - lowpass(noise, 200, 2)
    return band * np.sin(np.pi * x) ** 3 * 0.5


def tick(f=1500):
    x = np.arange(int(0.09 * RATE)) / RATE
    return np.sin(2 * np.pi * f * x) * np.exp(-x * 70) * np.clip(x / 0.001, 0, 1)


def chime(*notes):
    x = np.arange(int(1.8 * RATE)) / RATE
    return sum(np.sin(2 * np.pi * note(n) * x) * np.exp(-x * 3) for n in notes) * np.clip(x / 0.004, 0, 1)


def thud():
    x = np.arange(int(0.5 * RATE)) / RATE
    return np.sin(2 * np.pi * (70 * x + 40 * np.exp(-x * 25) / 25)) * np.exp(-x * 9)


def typing(at, length, per_second):
    for k in range(int(length * per_second)):
        click = lowpass(random.standard_normal(int(0.018 * RATE)), 3500) * np.linspace(1, 0, int(0.018 * RATE)) ** 3
        add(effects, click, at + (k + random.random() * 0.5) / per_second, 0.035 + 0.02 * random.random(), 0.3)


for at in [lines["orm"] - 0.5, 31.6, lines["tree"] - 0.5, lines["walk"] - 0.6, lines["compile"] - 0.6, lines["spellings"] - 0.4, lines["nine"] + 0.2, 96.8, 124.3, 151.6]:
    add(effects, whoosh(), at, 0.16, 0.2)
for i in range(5):
    add(effects, tick(note(81 + (0, 2, 4, 7, 9)[i])), lines["tree"] + 0.35 + i * 0.62, 0.10, 0.4)
for i in range(9):
    add(effects, tick(note(79 + (0, 2, 4, 7, 9, 12, 14, 16, 19)[i])), lines["nine"] + 2.1 + i * 0.2, 0.07, -0.5 + i / 8)
for name in ("sqlite", "mysql", "mssql", "early", "production", "honest"):
    add(effects, tick(1100), lines[name] - 0.05, 0.09, 0.3)
add(effects, thud(), lines["strings"] + 3.3, 0.35)
add(effects, thud(), lines["rollback"] + 1.1, 0.35)
add(effects, chime(74, 78, 81), lines["value"] + 3.1, 0.035)
add(effects, chime(74, 81, 86), lines["commit"] + 0.7, 0.04)
add(effects, chime(62, 69, 74, 78), lines["meet"] - 0.5, 0.05)
add(effects, chime(62, 69, 74, 81), 169.8, 0.05)
typing(0.8, 4.2, 11)
typing(lines["chain"], 3.6, 12)
for name, offset, length in (("create", 0, 1.3), ("create", 2.1, 1.4), ("migrate", 0, 0.6), ("migrate", 1.7, 0.7), ("checksum", 0.6, 2.1), ("checksum", 3.1, 0.7), ("ask", 0.3, 2.1)):
    typing(lines[name] + offset, length, 13)


def level(source, target, lufs):
    """Two-pass loudness normalization with a true peak limit."""
    shape = f"loudnorm=I={lufs}:TP=-2:LRA=11"
    probe = subprocess.run(["ffmpeg", "-hide_banner", "-i", source, "-af", shape + ":print_format=json", "-f", "null", "-"], capture_output=True, text=True, check=True).stderr
    seen = json.loads(re.search(r"\{[^{}]*\}", probe).group())
    measured = ":".join(f"measured_{k}={seen['input_' + v]}" for k, v in (("I", "i"), ("TP", "tp"), ("LRA", "lra"), ("thresh", "thresh")))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", source, "-af", f"{shape}:{measured}:offset={seen['target_offset']}:linear=true", "-ar", str(RATE), target], check=True)


narration = ROOT / "public/narration.wav"
leveled = ROOT / "public/leveled.wav"
level(narration, leveled, -17)
leveled.replace(narration)

voice, _ = sf.read(narration)
envelope = sosfiltfilt(butter(1, 2.0, fs=RATE, output="sos"), np.abs(voice[:N]))
envelope = np.pad(envelope, (0, N - len(envelope)))
duck = 1 - 0.6 * np.clip(envelope / 0.03, 0, 1)
duck = sosfiltfilt(butter(1, 1.5, fs=RATE, output="sos"), duck)
clock = np.arange(N) / RATE
fade = np.clip(clock / 3, 0, 1) * np.clip((timeline["duration"] - clock) / 2.5, 0, 1)
sf.write(ROOT / "public/bed.wav", (music * duck[:, None] * 1.5 + effects) * fade[:, None], RATE)

subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=gray:s=1920x1080,noise=alls=60:allf=u,format=gray", "-frames:v", "1", ROOT / "public/grain.png"], check=True)
