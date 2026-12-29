# Test fixtures

`subtitled.mkv` is a generated blue picture with one embedded SubRip cue, used by the subtitle rendering test. It holds no third-party content and is under the licence of the project. To regenerate it:

```bash
printf '1\n00:00:00,000 --> 00:00:03,000\nSALOKINO\n' > cue.srt
ffmpeg -f lavfi -i "color=c=blue:s=640x360:r=1:d=10" -i cue.srt -c:v libx264 -preset veryslow -tune stillimage -pix_fmt yuv420p -c:s srt -disposition:s:0 default subtitled.mkv
```
