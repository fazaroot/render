# Reference-Style Neat Layout Template (Faza Clips, original)

Revision 2026-12-20 (user feedback, reference layout studied, not copied):
cream graph paper, LOTS of whitespace, small-medium flat minimal icons
centered (~40% frame width), tiny mono labels, slim tall pixel presenter
bottom-left grounded, typewriter monospace lowercase text (Courier Prime
Bold, OFL, bundled in fonts/), keyword in pink highlight box, caption line
in top-third under title following narration. Renderer RUST
(rust/src/main.rs, SDF shapes + fontdue), Python only TTS/alignment prep.
Render on GitHub Actions (fazaroot/render), MP4 artifact only.

Canvas 1080x1920, 30 fps.

## Fixed zones (same every scene)

| Zone | Position | Rule |
| --- | --- | --- |
| Title | left x110, y330/396, mono lowercase 54px | below top 250px platform band |
| Caption | left x110, fixed y545 | top-third under title, 2-4 words mono lowercase, active keyword pink highlight box, never bottom UI |
| Central icon | center (560,1010), scale 0.56 | ONE flat minimal icon ~40% width, soft rounded corners, tiny mono label under at y1362 |
| Pixel presenter | bottom-left, feet ground line y1568 | SLIM tall sprite (8px cells, 48 cells tall): small head, narrow torso, long legs, feet planted + contact shadow + ground line, no floating; dark hood, white face, pointing arm, mouth sync |

## Rules
- Whitespace is a feature: objects small-medium, never huge.
- Font: Courier Prime Bold monospace, lowercase everywhere.
- Presenter slim humanoid proportions, grounded; only upper body sways.
- Original character/design; reference only for layout traits.

## Pipeline
1. audio/narrate_align.py: Dracin C voice + faster-whisper alignment.
2. rust/ cargo build --release; soft-render . pipes rawvideo to ffmpeg.
3. GitHub Actions render, MP4 artifact.
