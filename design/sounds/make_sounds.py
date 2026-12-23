"""Makes the sounds of the app (FR-UI-08): python3 design/sounds/make_sounds.py

Each sound is computed here, from decaying sine waves and noise, and nothing in it is recorded or taken from elsewhere.
A piece that is put on a wooden board makes a few tones of the wood, which fade at different speeds, and a very short
noise when both touch. The numbers below are those tones: (frequency in Hz, loudness, seconds until it is a third).
"""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 44_100
OUT = Path(__file__).parents[2] / "apps/ui/src/lib/sounds"

# Laptop speakers play little below 300 Hz, so most of the loudness is above.
BOARD = [(238, 0.7, 0.030), (523, 1.0, 0.022), (1130, 0.6, 0.012), (2240, 0.3, 0.007), (3650, 0.14, 0.004)]
PIECES = [(1480, 0.55, 0.010), (2710, 0.42, 0.007), (4260, 0.22, 0.004)]
# A bar of a marimba: its second tone is two octaves above the first.
BAR = [(659.3, 1.0, 0.110), (2637, 0.18, 0.028), (6060, 0.05, 0.008)]


def silence(seconds):
    return [0.0] * round(RATE * seconds)


def add(sound, at, level, tones, noise=0.0, attack=0.0006):
    """Adds one knock or note to `sound`, `at` seconds after its start."""
    chance = random.Random(round(at * 1000) + len(tones))
    first = round(at * RATE)
    smooth = 0.0
    for i in range(len(sound) - first):
        t = i / RATE
        rise = 1 - math.exp(-t / attack)
        value = sum(a * math.exp(-t / fade) * math.sin(2 * math.pi * f * t) for f, a, fade in tones)
        # Noise without its highest part, which would hiss.
        smooth += 0.35 * (chance.uniform(-1, 1) - smooth)
        value += noise * math.exp(-t / 0.0025) * smooth
        sound[first + i] += level * rise * value


def write(name, sound, peak=0.7):
    loudest = max(map(abs, sound))
    fade = round(0.02 * RATE)
    samples = []
    for i, value in enumerate(sound):
        end = min(1.0, (len(sound) - 1 - i) / fade)
        samples.append(round(32767 * peak * end * value / loudest))
    with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(struct.pack(f"<{len(samples)}h", *samples))


# The piece touches the board with its edge, and a moment later it stands.
move = silence(0.16)
add(move, 0, 1.0, BOARD, noise=0.9)
add(move, 0.011, 0.28, BOARD, noise=0.3)
write("move", move)

# Two pieces touch, and then the one that takes is put down.
capture = silence(0.22)
add(capture, 0, 0.75, PIECES, noise=1.2)
add(capture, 0.052, 1.0, BOARD, noise=1.0)
add(capture, 0.064, 0.3, BOARD, noise=0.3)
write("capture", capture)

# A move with a soft note, to look up.
check = silence(0.42)
add(check, 0, 0.8, BOARD, noise=0.8)
add(check, 0.045, 0.85, BAR, attack=0.002)
# A note sounds louder than a knock of the same height.
write("check", check, peak=0.42)
