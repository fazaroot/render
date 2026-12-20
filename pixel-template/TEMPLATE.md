# Pixel Presenter + Soft UI Neat-Layout Template (Faza Clips, original)

Revision 2026-12-20 (user feedback): pixel-art presenter is BACK, combined
with soft rounded UI objects. Caption placement follows short-form safe-zone
research. Font is Poppins ExtraBold (Quicksand rejected). Renderer is RUST
(`rust/src/main.rs`, SDF shapes + fontdue text, rawvideo pipe to ffmpeg);
Python only for TTS/alignment prep. Render on GitHub Actions
(`fazaroot/render`), MP4 as artifact only.

Canvas 1080x1920, 30 fps. Light graph-paper background, pastel blobs.

## Fixed zones / safe zones (same every scene, every episode)

| Zone | Position | Rule |
| --- | --- | --- |
| Title | y 308 + 392, Poppins ExtraBold 70px | below top 250px platform band, max 2 lines, yellow marker underline y452 |
| Central object | center (540, 860) | ONE large recognizable soft object (phone/shield/vault/crown/house/gear), rounded corners >=30px, soft shadow, pastel, slide-in + float |
| Plate label | y 1212 | white pill, soft shadow, Poppins 42px |
| Caption | **fixed y 1362, center x 470** | safe zone y1250-1420 (above bottom 400px UI), clear of right 150px button column, 2-4 words, 72px auto-shrink to fit 790px, one keyword highlighted pink/yellow |
| Pixel presenter | bottom-left x62-342, top ~y1452 | pixel-art stickman (10px cells, hard edges): dark pointed hood, white face, pointing/waving arm, mouth RMS sync, blink, mood brows; never collides with caption |

## Rules

- Objects: proper recognizable shapes/proportions, soft rounded corners,
  anti-aliased SDF edges, soft shadows, pastel palette. No abstract blobs.
- Presenter only is pixel-art; UI/objects stay smooth soft.
- Font: Poppins ExtraBold (700-800) for title/caption/labels.
- Caption position never moves between scenes.

## Pipeline

1. `audio/narrate_align.py`: Dracin C stock voice (Edge TTS
   id-ID-ArdiNeural +8%, pitch -10 Hz), faster-whisper alignment.
2. `rust/` cargo build --release; `soft-render .` pipes rawvideo to ffmpeg.
3. GitHub Actions render, MP4 artifact.
