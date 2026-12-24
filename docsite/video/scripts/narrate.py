"""Turns narration/script.json into speech, captions, and the timeline the animation follows.

Usage: python scripts/narrate.py <folder with kokoro-v1.0.onnx and voices-v1.0.bin>
Writes public/narration.wav, src/generated/timeline.json, and narration/captions.srt.
"""

import json
import re
import sys
from pathlib import Path

import numpy as np
import soundfile as sf
from kokoro_onnx import Kokoro

ROOT = Path(__file__).resolve().parent.parent
MODELS = Path(sys.argv[1])
SENTENCE_GAP = 0.32
MIN_LINE_GAP = 0.45
MAX_LINE_GAP = 1.5
CAPTION_CHARS = 58

script = json.loads((ROOT / "narration/script.json").read_text())
kokoro = Kokoro(str(MODELS / "kokoro-v1.0.onnx"), str(MODELS / "voices-v1.0.bin"))


def speak(text):
    phonemes = kokoro.tokenizer.phonemize(text, "en-us")
    # The model reads "Kiseri" as "kai-sree"; this is kee-SEH-ree.
    phonemes = phonemes.replace("kˈaɪsɹi", "kisˈɛɹi")
    # S-Q-L-ite, as its author says it, instead of "S-Q lite".
    phonemes = phonemes.replace("ˌɛskjˈuː lˈaɪt", "ˌɛskjˌuːˈɛlˌaɪt")
    audio, rate = kokoro.create(phonemes, voice=script["voice"], speed=script["speed"], is_phonemes=True, trim=True)
    loud = np.flatnonzero(np.abs(audio) > 0.01)
    audio = audio[max(0, loud[0] - rate // 50) : loud[-1] + rate // 8].copy()
    fade = rate // 100
    audio[:fade] *= np.linspace(0, 1, fade)
    audio[-fade:] *= np.linspace(1, 0, fade)
    return audio, rate


def split_caption(text):
    """Breaks a sentence at a comma, or else at a word, so that a caption fits one line."""
    if len(text) <= CAPTION_CHARS:
        return [text]
    middle = len(text) / 2
    breaks = [m.end() for m in re.finditer(r", ", text)] or [
        m.end() for m in re.finditer(r" (?=(?:that|has|how|and|with|the) )", text)
    ]
    at = min(breaks, key=lambda i: abs(i - middle))
    return split_caption(text[:at].strip()) + split_caption(text[at:].strip())


def quietest(audio, rate, at):
    """The quietest point near `at` seconds, where a caption can change without cutting a word."""
    window = rate // 50
    level = np.convolve(audio**2, np.ones(window) / window, "same")
    low, high = max(0, int((at - 0.35) * rate)), min(len(audio), int((at + 0.35) * rate))
    return (low + int(np.argmin(level[low:high]))) / rate


total = script["scenes"][-1]["end"]
track = None
lines, captions, scenes = {}, [], {}
for scene in script["scenes"]:
    scenes[scene["id"]] = [scene["start"], scene["end"]]
    spoken = []
    for line in scene["lines"]:
        sentences = [(s, *speak(s)) for s in re.split(r"(?<=[.!?]) ", line["text"])]
        length = sum(len(a) / r for _, a, r in sentences) + SENTENCE_GAP * (len(sentences) - 1)
        spoken.append((line["id"], sentences, length))
    lead = scene["lines"][0]["at"]
    room = scene["end"] - scene["start"] - lead - sum(length for *_, length in spoken) - 0.8
    gap = min(MAX_LINE_GAP, room / max(1, len(spoken) - 1))
    print(f"{scene['id']:10} speech {sum(l for *_, l in spoken):5.1f}s  gap {gap:.2f}s")
    if gap < MIN_LINE_GAP:
        sys.exit(f"scene {scene['id']} is too short for its narration")
    cursor = scene["start"] + lead
    for line_id, sentences, length in spoken:
        lines[line_id] = [round(cursor, 3), round(cursor + length, 3)]
        for text, audio, rate in sentences:
            if track is None:
                track = np.zeros(int(total * rate), dtype=np.float32)
            start = int(cursor * rate)
            track[start : start + len(audio)] += audio
            parts, seconds, edge = split_caption(text), len(audio) / rate, 0.0
            for i, part in enumerate(parts):
                share = sum(map(len, parts[: i + 1])) / sum(map(len, parts))
                end = seconds if i == len(parts) - 1 else quietest(audio, rate, seconds * share)
                captions.append({"start": round(cursor + edge, 3), "end": round(cursor + end, 3), "text": part})
                edge = end
            cursor += seconds + SENTENCE_GAP
        cursor += gap - SENTENCE_GAP


def stamp(seconds):
    ms = round(seconds * 1000)
    return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02},{ms % 1000:03}"


sf.write(ROOT / "public/narration.wav", track / np.abs(track).max() * 0.8, rate)
timeline = {"duration": total, "scenes": scenes, "lines": lines, "captions": captions}
(ROOT / "src/generated/timeline.json").write_text(json.dumps(timeline, indent=2, ensure_ascii=False) + "\n")
srt = "\n".join(f"{i}\n{stamp(c['start'])} --> {stamp(c['end'])}\n{c['text']}\n" for i, c in enumerate(captions, 1))
(ROOT / "narration/captions.srt").write_text(srt)
