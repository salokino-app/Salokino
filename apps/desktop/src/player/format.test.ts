import { describe, expect, it } from 'vitest';
import { formatTime, titleFromPath } from './format';

describe('formatTime', () => {
  it('formats minutes and seconds', () => {
    expect(formatTime(0)).toBe('0:00');
    expect(formatTime(65.9)).toBe('1:05');
  });

  it('adds hours from one hour', () => {
    expect(formatTime(3723)).toBe('1:02:03');
  });

  it('treats invalid values as zero', () => {
    expect(formatTime(-4)).toBe('0:00');
    expect(formatTime(Number.NaN)).toBe('0:00');
  });
});

describe('titleFromPath', () => {
  it('keeps the file name without its extension', () => {
    expect(titleFromPath('/home/me/videos/Big Buck Bunny.mkv')).toBe(
      'Big Buck Bunny',
    );
    expect(titleFromPath('C:\\Salokino\\videos\\sample.h264.mp4')).toBe(
      'sample.h264',
    );
  });

  it('keeps a name that starts with a dot whole', () => {
    expect(titleFromPath('/videos/.mp4')).toBe('.mp4');
  });
});
