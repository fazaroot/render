# Soft Rounded Neat-Layout Template (Faza Clips, original design)

Revision 2026-12-20: user feedback "masih kotak kotak" - the chunky pixel
look is gone. UI is now soft: large rounded corners everywhere, smooth
anti-aliased vector shapes, soft drop shadows, pastel palette, rounded
friendly font. Renderer is RUST (`rust/src/main.rs`, SDF shapes + fontdue
text, rawvideo pipe to ffmpeg). Python is used only for TTS/alignment prep.

Canvas 1080x1920, 30 fps. Light graph-paper background with soft pastel
corner blobs, grid every 54 px, soft pink margin line.

## Fixed zones (same every scene, every episode)

| Zone | Position | Rule |
| --- | --- | --- |
| Title | top-center, 74 px rounded bold | max 2 short lines, yellow marker pill underline |
| Central object | center (540, 830) | ONE large soft object per scene, slide-in, gentle float |
| Plate label | center y 1356 | white pill, soft shadow, 47 px rounded font |
| Presenter | bottom-left | cute soft rounded stickman (white round face, dark hood, capsule limbs), mouth RMS sync, blink, mood brows, point/wave |
| Caption | bottom y 1748, 66 px | 2-3 words, active keyword on soft pink/yellow marker pill |

## Soft rendering rules

- Every card/phone/panel/plate/button: corner radius >= 30 px, usually 42-70.
- Shapes drawn as signed-distance fields in Rust, anti-aliased edges,
  soft blurred shadows (SDF falloff). No nearest-neighbour pixel upscale.
- Pastel palette: coral, peach, mint, sky, lavender, gold on warm paper.
- Font: Quicksand Bold (fallback Nunito Bold) via fontdue, consistent for
  title/plate/caption, slight letter tracking.

## Pipeline

1. `audio/narrate_align.py` (Python prep only): Dracin C stock voice
   (Edge TTS id-ID-ArdiNeural +8%, pitch -10 Hz), faster-whisper alignment.
2. `rust/` cargo build --release; `soft-render .` renders frames and pipes
   rawvideo to ffmpeg with narration, H.264 + AAC MP4.
3. Render runs on GitHub Actions (`fazaroot/render`), MP4 as artifact only.
