# Pixel Neat-Layout Template (Faza Clips, original design)

Inspired only by the idea of consistent layout. Character, assets, and text are
original: our stickman identity (white round head, dark pointed hood) drawn as
pixel art. Do not copy any other creator's character, assets, or wording.

Canvas 1080x1920, 30 fps. Light graph-paper notebook background
(paper #FAF7EE, grid lines every 54 px, soft red margin line at x=86,
slow grid drift for parallax).

## Fixed zones (same every scene, every episode)

| Zone | Position | Rule |
| --- | --- | --- |
| Title | top-center, y 118 and 204, 72 px bold dark ink | max 2 short lines, yellow marker underline at y 268-282 |
| Central object | center x=540, box 800x800 at y 430 | ONE large pixel object per scene, slide-in from right, gentle float |
| Plate label | center, y 1346-1426 | one short white rounded plate, 46 px, auto width |
| Presenter | bottom-left, x 56, y 1252, 304x384 | small pixel stickman, pointing or waving, mouth from RMS envelope, blink, mood brows |
| Caption | bottom-center, y 1735, 64 px bold dark ink | 2-3 words, active keyword gets soft pink/yellow marker block behind it |

Generous whitespace: nothing outside these zones except small scene props
inside the central object box. No black caption background, no dark scenes.

## Pixel rendering

Objects and presenter are drawn on a 1/4-size layer and upscaled with
NEAREST neighbour (4 px pixels), so edges stay chunky. Title, plate, and
captions stay crisp text on the paper.

## Flow

Objects change per narration beat (flowing contextual places), slide
transition at each scene start, grid parallax drift, presenter gestures
(point on warning beats, wave on calm/closing beats), mouth synced to the
RMS envelope from alignment.

## Pipeline

1. `audio/narrate_align.py` - Dracin C stock voice (Edge TTS
   id-ID-ArdiNeural, rate +8%, pitch -10 Hz, dramatic pauses,
   loudnorm -16 LUFS), faster-whisper word alignment, `audio/timings.txt`.
2. `render_pixel.py frames` - render JPG frames.
3. ffmpeg encode H.264 + AAC.
4. Render runs on GitHub Actions (`fazaroot/render`), MP4 as artifact only.
