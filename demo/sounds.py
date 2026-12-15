"""Render the Porcelain pack. The resonator, key bed and rebound use no recordings."""
from math import exp, sin, tau
from pathlib import Path
from random import Random
import struct
import wave

out = Path(__file__).resolve().parents[1] / "porcelain"
out.mkdir(exist_ok=True)
rate = 48000
rng = Random(417)

def strike(name, pitch, width):
    pitch *= rng.uniform(.949, 1.051)
    samples = [0.] * 7680
    # Cap contact, switch bottoming out, quieter return.
    for start, amplitude, tune in [(0, .48, 1.28), (rng.randrange(98, 216), 1., 1.),
                                   (rng.randrange(1350, 2350), .24, 1.53)]:
        modes = [(215, .50, .010), (479, .54, .007), (1022, .36, .006),
                 (2167, .27, .011), (3495, .16, .014), (5839, .14, .004)]
        modes = [(tau * f * pitch * tune * rng.uniform(.96, 1.04), a, d * width)
                 for f, a, d in modes]
        noise = 0
        for i in range(start, len(samples)):
            t = (i - start) / rate
            noise = .54 * noise + .46 * rng.uniform(-1, 1)
            body = sum(a * sin(f*t) * exp(-t/d) for f, a, d in modes)
            impact = noise * (1.7 * exp(-t/.002) + .26 * exp(-t/.012))
            samples[i] += amplitude * (body + impact) * (1-exp(-t/.00012))
    gain = rng.uniform(24800, 29600) / max(map(abs, samples))
    with wave.open(str(out / name), "wb") as wav:
        wav.setparams((1, 2, rate, 0, "NONE", ""))
        wav.writeframes(b"".join(struct.pack("<h", round(gain*v)) for v in samples))

for kind, pitch, width, count in [("key", 1., 1., 7), ("space", .63, 1.53, 3), ("enter", .79, 1.22, 3)]:
    for n in range(1, count + 1):
        strike(f"porcelain-{kind}{n}.wav", pitch, width)
