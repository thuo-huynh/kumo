Made with ffmpeg: 12 s, a tone of 200 Hz in the first second, 400 Hz in the second, and so on.
`steps.webm` is WebM-Opus and `steps.m4a` fragmented M4A-AAC with a `sidx`, as YouTube serves them.

```sh
SRC="aevalsrc=0.5*sin(2*PI*200*(1+floor(t))*t):s=48000:d=12"
ffmpeg -f lavfi -i "$SRC" -c:a libopus -b:a 32k -f webm -dash 1 -cluster_time_limit 2000 steps.webm
ffmpeg -f lavfi -i "$SRC" -ar 44100 -c:a aac -b:a 48k -movflags +frag_keyframe+empty_moov+default_base_moof+global_sidx -frag_duration 2000000 steps.m4a
ffmpeg -f lavfi -i "$SRC" -ar 44100 -ac 1 -b:a 32k steps.mp3
ffmpeg -f lavfi -i "$SRC" -ar 22050 -ac 1 -b:a 32k -write_xing 0 steps-22.mp3
```

`quiet.webm` is 8 s of a 1 kHz tone at 0.08; `tail.webm` 2 s of 440 Hz and 3 s of silence.

`beat128.webm` (A minor, clicks at 1 kHz, first downbeat at 0.2 s) and `beat122.webm` (C major, clicks at
3 kHz, first downbeat at 0.35 s) are 34 s with a low thump on every fourth beat.

`local.*` stand for the files of a Local folder: 3 s of the same steps at 16 kHz.

```sh
SRC="aevalsrc=0.5*sin(2*PI*200*(1+floor(t))*t):s=16000:d=3"
ffmpeg -f lavfi -i "$SRC" -b:a 32k local.mp3      # with tags and a cover
ffmpeg -f lavfi -i "$SRC" -c:a flac local.flac
ffmpeg -f lavfi -i "$SRC" -c:a aac -b:a 32k local.m4a
ffmpeg -f lavfi -i "$SRC" -c:a alac local-alac.m4a
ffmpeg -f lavfi -i "$SRC" -c:a pcm_s16le local.wav
```
