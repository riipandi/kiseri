# Kiseri explainer video

A three-minute film about Kiseri, built with [Remotion](https://www.remotion.dev). The narration sets the timing: the animation reads the start of every spoken line from `src/generated/timeline.json`.

## Preview and render

```sh
npm ci
npm run dev
npm run render
```

`npm run render` writes `out/kiseri-explainer.mp4` at 1920x1080 and 60 fps. Add `-- --scale=2` for 4K. If Remotion cannot download its browser, pass `-- --browser-executable=<path to chrome-headless-shell>`.

The audio in `public/` is not in git. Build it once before the first preview.

## Update the homepage

The docsite homepage plays a smaller copy at 30 fps. After a new render, run these from this folder and commit both files:

```sh
ffmpeg -y -i out/kiseri-explainer.mp4 -vf "hqdn3d=3:3:6:6,fps=30" -c:v libx264 -preset slow -crf 28 -pix_fmt yuv420p -c:a aac -b:a 128k -movflags +faststart ../docs/public/kiseri-explainer.mp4
ffmpeg -y -ss 67.1 -i out/kiseri-explainer.mp4 -frames:v 1 -vf scale=1600:-1 -c:v libwebp -quality 82 ../docs/public/kiseri-explainer.webp
```

Each new copy adds about 11 MB to the repository's history, so replace it only for a release worth showing.

## Rebuild the inputs

| Change | Run |
| --- | --- |
| Narration (`narration/script.json`) | `python scripts/narrate.py <models>`, then `python scripts/score.py` |
| Music or sound effects (`scripts/score.py`) | `python scripts/score.py` |
| Rust snippets (`samples/src/main.rs`) | `node scripts/build-samples.mjs` |
| Terminal session | `cargo build --release -p kiseri-cli`, then `python3 scripts/record-cli.py ../../target/release/kiseri` |

The two audio scripts need `pip install kokoro-onnx soundfile scipy` and `ffmpeg`. `<models>` is a folder with `kokoro-v1.0.onnx` and `voices-v1.0.bin` from the [kokoro-onnx release](https://github.com/thewh1teagle/kokoro-onnx/releases/tag/model-files-v1.0).

`samples/` compiles and runs every snippet on screen, and the SQL and errors in the film are its output. The terminal scene replays a recorded session: typing is animated and idle time is cut, but the output is unchanged. After a Kiseri release, run both again, because the film shows the version.

`narration/captions.srt` holds the captions, and the same text is burned into the picture.

## Sources and licenses

| Part | Source | License |
| --- | --- | --- |
| Voice | Kokoro 82M v1.0, voice `af_heart` | Apache-2.0 |
| Music and sound effects | Synthesized by `scripts/score.py` | Same as Kiseri |
| Fonts | Geom and JetBrains Mono, from Fontsource | OFL-1.1 |
| Video framework | Remotion | [Remotion license](https://www.remotion.dev/license): free for individuals and small teams, paid for larger companies |
