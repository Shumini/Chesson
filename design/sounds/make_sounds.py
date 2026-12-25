"""Makes the sounds of the app (FR-UI-08) from recordings: python3 design/sounds/make_sounds.py

The recordings are single knocks of real chess pieces on a real board, cut out of longer files and otherwise unchanged;
README.md says where they come from. Here the rumble of the room is taken out, each knock is cut to where it starts and
faded out, and all sounds get the loudness that suits them. Nothing is computed or added.
"""

import math
import struct
import wave
from pathlib import Path

RATE = 48_000
HERE = Path(__file__).parent
OUT = HERE.parents[1] / "apps/ui/src/lib/sounds"

# Each sound: its loudness in LUFS, its length in ms, and its knocks as (recording, start in ms, level, length in ms).
SOUNDS = {
    # A piece is put on the board.
    "move": (-23.2, 300, [("put-down", 0, 1.0, 300)]),
    # Two pieces touch, and then the one that takes is put down.
    "capture": (-22.2, 360, [("touch", 0, 0.65, 200), ("put-down-hard", 72, 1.0, 288)]),
    # Two firm knocks, to look up.
    "check": (-23.2, 460, [("knock", 0, 0.6, 250), ("put-down", 130, 1.0, 300)]),
}


def samples_of(milliseconds):
    return round(milliseconds / 1000 * RATE)


def filtered(sound, b, a):
    """The sound after a filter with two poles and two zeros."""
    out = []
    x1 = x2 = y1 = y2 = 0.0
    for x in sound:
        y = b[0] * x + b[1] * x1 + b[2] * x2 - a[0] * y1 - a[1] * y2
        x1, x2, y1, y2 = x, x1, y, y1
        out.append(y)
    return out


def without_rumble(sound, cutoff=70):
    """Takes out what is below `cutoff` Hz, once in each direction, so that the knock keeps its shape."""
    k = math.tan(math.pi * cutoff / RATE)
    norm = 1 / (1 + math.sqrt(2) * k + k * k)
    b = (norm, -2 * norm, norm)
    a = (2 * (k * k - 1) * norm, (1 - math.sqrt(2) * k + k * k) * norm)
    return filtered(filtered(sound, b, a)[::-1], b, a)[::-1]


def loudness(sound):
    """The loudest 100 ms in LUFS, weighted by ear as in ITU-R BS.1770."""
    heard = filtered(sound, (1.53512485958697, -2.69169618940638, 1.19839281085285), (-1.69065929318241, 0.73248077421585))
    heard = filtered(heard, (1, -2, 1), (-1.99004745483398, 0.99007225036621))
    window = samples_of(100)
    total = loudest = 0.0
    for i, value in enumerate(heard):
        total += value * value
        if i >= window:
            total -= heard[i - window] ** 2
        loudest = max(loudest, total)
    return -0.691 + 10 * math.log10(loudest / window)


def knock(name, milliseconds):
    """A recording from just before it is heard, as loud as it can be, with its end faded out."""
    with wave.open(str(HERE / "recordings" / f"{name}.wav"), "rb") as file:
        if (file.getnchannels(), file.getsampwidth(), file.getframerate()) != (1, 2, RATE):
            raise ValueError(f"{name}.wav must have one channel of 16 bits at {RATE} Hz")
        count = file.getnframes()
        sound = [value / 32768 for value in struct.unpack(f"<{count}h", file.readframes(count))]
    sound = without_rumble(sound)
    loudest = max(map(abs, sound))
    first = next(i for i, value in enumerate(sound) if abs(value) > 0.06 * loudest)
    first = max(0, first - samples_of(1.5))
    sound = [value / loudest for value in sound[first : first + samples_of(milliseconds)]]
    rise, fade = samples_of(1), round(0.6 * len(sound))
    for i in range(rise):
        sound[i] *= i / rise
    for i in range(fade):
        sound[len(sound) - fade + i] *= 0.5 * (1 + math.cos(math.pi * i / (fade - 1)))
    return sound


def write(name, target, milliseconds, knocks):
    sound = [0.0] * samples_of(milliseconds)
    for recording, at, level, length in knocks:
        for i, value in enumerate(knock(recording, length), samples_of(at)):
            if i < len(sound):
                sound[i] += level * value
    gain = 10 ** ((target - loudness(sound)) / 20)
    peak = gain * max(map(abs, sound))
    if peak > 0.89:
        raise ValueError(f"{name} would be cut off: its peak is {peak:.2f}")
    with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes(struct.pack(f"<{len(sound)}h", *(round(32767 * gain * value) for value in sound)))
    print(f"{name}: {target} LUFS, peak {peak:.2f}, {milliseconds} ms")


if __name__ == "__main__":
    for name, (target, milliseconds, knocks) in SOUNDS.items():
        write(name, target, milliseconds, knocks)
