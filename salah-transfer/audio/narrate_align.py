#!/usr/bin/env python3
"""Salah Transfer narration: Ardi normal stock Edge TTS id-ID-ArdiNeural,
rate +0%, pitch +0Hz, loudnorm -16 LUFS. Then faster-whisper
(base, id) word alignment + RMS mouth envelope -> audio/timings.txt.
Run with kit venv python (has faster_whisper, soundfile, numpy)."""
import difflib, json, os, re, subprocess, wave
import numpy as np
import soundfile as sf

BASE = os.path.dirname(os.path.abspath(__file__))
import shutil
EDGE = shutil.which("edge-tts") or os.path.expanduser("~/workspace/globalreach-cyber/ig-ep01/.venv/bin/edge-tts")
VOICE, PITCH, RATE = "id-ID-ArdiNeural", "+0Hz", "+0%"

# display script (captions) / spoken script (numbers spelled for TTS)
DISPLAY = [
 "Tiba-tiba ada uang masuk, lalu ada orang mengaku salah transfer. Harus gimana?",
 "Jangan langsung dikembalikan. Itu bisa modus penipuan.",
 "Uang itu bisa hasil pinjaman online atas namamu, tanpa kamu sadari.",
 "Atau uang penipuan yang dititipkan, supaya kamu yang kena tuduhan.",
 "Kalau kamu kembalikan ke rekening lain, utang dan masalahnya jadi tanggunganmu.",
 "Ada juga bukti transfer palsu. Uangnya sebenarnya tidak pernah masuk.",
 "Langkah satu: cek mutasi resmi di aplikasi bank. Jangan percaya screenshot.",
 "Langkah dua: jangan transfer balik sendiri, meski dia mendesak dan mengancam.",
 "Langkah tiga: hubungi bank lewat nomor resmi, ceritakan kejadiannya.",
 "Biarkan bank yang menarik kembali, kalau memang benar-benar salah transfer.",
 "Simpan bukti chat-nya. Uang nyasar jangan dikembalikan sendiri, serahkan ke bank.",
 "Follow me, biar aku semangat membagikan edukasi. Bagikan ke keluarga agar tidak ada yang tertipu. Sampai jumpa di video berikutnya!",
]
SPOKEN = [
 "Tiba-tiba ada uang masuk, lalu ada orang mengaku salah transfer. Harus gimana?",
 "Jangan langsung dikembalikan. Itu bisa modus penipuan.",
 "Uang itu bisa hasil pinjaman online atas namamu, tanpa kamu sadari.",
 "Atau uang penipuan yang dititipkan, supaya kamu yang kena tuduhan.",
 "Kalau kamu kembalikan ke rekening lain, utang dan masalahnya jadi tanggunganmu.",
 "Ada juga bukti transfer palsu. Uangnya sebenarnya tidak pernah masuk.",
 "Langkah satu: cek mutasi resmi di aplikasi bank. Jangan percaya screenshot.",
 "Langkah dua: jangan transfer balik sendiri, meski dia mendesak dan mengancam.",
 "Langkah tiga: hubungi bank lewat nomor resmi, ceritakan kejadiannya.",
 "Biarkan bank yang menarik kembali, kalau memang benar-benar salah transfer.",
 "Simpan bukti chat-nya. Uang nyasar jangan dikembalikan sendiri, serahkan ke bank.",
 "Follow me, biar aku semangat membagikan edukasi. Bagikan ke keluarga agar tidak ada yang tertipu. Sampai jumpa di video berikutnya!",
]
json.dump(DISPLAY, open(f"{BASE}/script_id.json", "w"), indent=1, ensure_ascii=False)

SR = 24000
GAP, LEAD, TAIL = 0.35, 0.6, 0.9
parts, lines, t = [], [], 0.0
for i, text in enumerate(SPOKEN):
    mp3 = f"{BASE}/line_{i:02d}.mp3"
    for attempt in range(6):
        r = subprocess.run([EDGE, "--voice", VOICE, f"--pitch={PITCH}", f"--rate={RATE}",
                            "--text", text, "--write-media", mp3],
                           capture_output=True, text=True)
        if r.returncode == 0 and os.path.getsize(mp3) > 1000:
            break
        print("edge-tts retry", i, attempt, (r.stderr or "")[-200:])
        import time; time.sleep(10 + attempt * 15)
    else:
        raise RuntimeError(f"edge-tts failed line {i}")
    wav = f"{BASE}/line_{i:02d}.wav"
    # warmth: gentle low-shelf lift + slight presence cut, loudness normalize-ish
    subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", mp3,
                    "-af", "loudnorm=I=-16:TP=-1.5:LRA=11",
                    "-ar", str(SR), "-ac", "1", wav], check=True)
    s, sr = sf.read(wav)
    s = s.astype(np.float32)
    dur = len(s) / sr
    lines.append({"i": i, "text": DISPLAY[i], "start": round(t + LEAD, 3),
                  "dur": round(dur, 3)})
    if i == 0:
        parts.append(np.zeros(int(LEAD * SR), dtype=np.float32))
    parts.append(s)
    parts.append(np.zeros(int(GAP * SR), dtype=np.float32))
    t += dur + GAP
    print(i, round(dur, 2))
total = LEAD + t - GAP + TAIL
vo = np.concatenate(parts)
vo = vo[:int(total * SR)] if len(vo) > int(total * SR) else \
    np.pad(vo, (0, int(total * SR) - len(vo)))
sf.write(f"{BASE}/vo.wav", vo, SR)
json.dump(lines, open(f"{BASE}/lines.json", "w"), indent=1, ensure_ascii=False)
print("vo", round(len(vo) / SR, 2), "s")

# voice sample (first two lines feel) as mp3
subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", f"{BASE}/line_00.wav",
                "-i", f"{BASE}/line_05.wav",
                "-filter_complex", "[0:a][1:a]concat=n=2:v=0:a=1",
                "-codec:a", "libmp3lame", "-q:a", "3",
                os.path.join(os.path.dirname(BASE), "voice_sample.mp3")],
               check=True)

# 16k copy for whisper
subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", f"{BASE}/vo.wav",
                "-ar", "16000", "-ac", "1", "-sample_fmt", "s16",
                f"{BASE}/vo16.wav"], check=True)
with wave.open(f"{BASE}/vo16.wav", "rb") as wf:
    pcm = np.frombuffer(wf.readframes(wf.getnframes()),
                        dtype=np.int16).astype(np.float32) / 32768.0

from faster_whisper import WhisperModel
model = WhisperModel("base", device="cpu", compute_type="int8")
segments, info = model.transcribe(pcm, language="id", word_timestamps=True)
w_words = [{"w": w.word.strip(), "s": round(w.start, 3), "e": round(w.end, 3)}
           for seg in segments for w in (seg.words or [])]
print("whisper words:", len(w_words))
print("transcript:", " ".join(w["w"] for w in w_words))

script = [{"w": w, "line": li} for li, s in enumerate(DISPLAY) for w in s.split()]
norm = lambda w: re.sub(r"[^\w%]", "", w.lower())
sm = difflib.SequenceMatcher(a=[norm(x["w"]) for x in script],
                             b=[norm(x["w"]) for x in w_words], autojunk=False)
aligned = [None] * len(script)
for tag, i1, i2, j1, j2 in sm.get_opcodes():
    if tag == "equal":
        for k in range(i2 - i1):
            aligned[i1 + k] = w_words[j1 + k]
print("matched", sum(bool(a) for a in aligned), "/", len(script))
for i, a in enumerate(aligned):
    if a:
        continue
    prev = next((aligned[j] for j in range(i - 1, -1, -1) if aligned[j]), None)
    nxt = next((aligned[j] for j in range(i + 1, len(script)) if aligned[j]), None)
    # keep interpolated words inside their own line's span when possible
    li = script[i]["line"]
    lo = lines[li]["start"]
    hi = lines[li]["start"] + lines[li]["dur"]
    s0 = prev["e"] if prev else lo
    e0 = nxt["s"] if nxt else hi
    s0 = min(max(s0, lo), hi - 0.1)
    e0 = max(min(e0, hi), s0 + 0.1)
    aligned[i] = {"w": script[i]["w"], "s": round(s0, 3), "e": round(e0, 3),
                  "interp": True}
# enforce monotonic starts
for i in range(1, len(aligned)):
    if aligned[i]["s"] < aligned[i - 1]["s"]:
        aligned[i]["s"] = aligned[i - 1]["s"]
        aligned[i]["e"] = max(aligned[i]["e"], aligned[i]["s"] + 0.05)
out = [{"w": sw["w"], "s": a["s"], "e": a["e"], "line": sw["line"]}
       for sw, a in zip(script, aligned)]
json.dump(out, open(f"{BASE}/words.json", "w"), indent=1, ensure_ascii=False)

FPS = 30
per = SR // FPS
n = int(np.ceil(len(vo) / per))
rms = np.zeros(n)
for f in range(n):
    segm = vo[f * per:(f + 1) * per]
    rms[f] = np.sqrt(np.mean(segm ** 2)) if len(segm) else 0
normv = rms / (np.percentile(rms, 95) + 1e-9)
smv = np.convolve(np.pad(normv, (1, 1), mode="edge"), np.ones(3) / 3, mode="valid")
smv = np.clip(smv, 0, 1)
smv[smv < 0.12] = 0
with open(f"{BASE}/timings.txt", "w") as f:
    f.write(f"DUR {len(vo) / SR:.3f}\n")
    for o in out:
        f.write(f"WORD {o['s']:.3f} {o['e']:.3f} {o['line']} {o['w']}\n")
    f.write("MOUTH " + " ".join(f"{v:.3f}" for v in smv) + "\n")
print("mouth frames", len(smv), "nonzero%", round(100 * np.mean(smv > 0), 1))
for l in lines:
    print(l)
