// Small media files made with ffmpeg on the spot: nothing is downloaded and
// nothing licensed is needed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

export function ffmpeg(file, args) {
  mkdirSync(dirname(file), { recursive: true });
  execFileSync('ffmpeg', ['-loglevel', 'error', '-y', ...args, file]);
}

const picture = seconds => [
  '-f',
  'lavfi',
  '-i',
  `testsrc=size=640x360:rate=25:duration=${seconds}`,
];
const tone = (seconds, frequency) => [
  '-f',
  'lavfi',
  '-i',
  `sine=frequency=${frequency}:duration=${seconds}`,
];

/** A film with two audio tracks and a subtitle file next to it. */
export function film(folder, name, seconds = 90) {
  const file = join(folder, `${name}.mkv`);
  ffmpeg(file, [
    ...picture(seconds),
    ...tone(seconds, 440),
    ...tone(seconds, 880),
    '-map',
    '0:v',
    '-map',
    '1:a',
    '-map',
    '2:a',
    '-metadata:s:a:0',
    'language=eng',
    '-metadata:s:a:1',
    'language=fre',
    '-pix_fmt',
    'yuv420p',
    '-shortest',
  ]);
  writeFileSync(
    join(folder, `${name}.en.srt`),
    `1\n00:00:00,000 --> 00:01:00,000\nSubtitle of ${name}\n`,
  );
  return file;
}

/** Two short episodes, so that autoplay can be reached quickly. */
export function series(folder, seconds = 24) {
  return [1, 2].map(episode => {
    const name = `The Show S01E0${episode}`;
    const file = join(folder, 'The Show', 'Season 01', `${name}.mkv`);
    ffmpeg(file, [
      ...picture(seconds),
      ...tone(seconds, 300),
      '-pix_fmt',
      'yuv420p',
      '-shortest',
    ]);
    writeFileSync(
      join(dirname(file), `${name}.en.srt`),
      `1\n00:00:00,000 --> 00:00:20,000\nEpisode ${episode}\n`,
    );
    return file;
  });
}

export function song(folder, title, track, seconds = 30) {
  const file = join(folder, `${title}.mp3`);
  const cover = join(folder, 'cover.png');
  ffmpeg(cover, [
    '-f',
    'lavfi',
    '-i',
    'color=c=teal:size=300x300',
    '-frames:v',
    '1',
  ]);
  // With an embedded cover, as ripped albums have.
  ffmpeg(file, [
    ...tone(seconds, 200 + track * 100),
    '-i',
    cover,
    '-map',
    '0:a',
    '-map',
    '1:v',
    '-c:v',
    'copy',
    '-disposition:v',
    'attached_pic',
    '-metadata',
    `title=${title}`,
    '-metadata',
    'artist=The Fixtures',
    '-metadata',
    'album=Test Tones',
    '-metadata',
    `track=${track}`,
  ]);
  return file;
}

/** The library most journeys start from. */
export function library(folder) {
  film(folder, 'Arrival (2016)');
  film(folder, 'Paprika (2006)');
  series(folder);
  song(join(folder, 'Music'), 'First Tone', 1);
  song(join(folder, 'Music'), 'Second Tone', 2);
  return folder;
}
