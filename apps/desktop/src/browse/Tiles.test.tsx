import { render } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { cachedPoster, type BrowseItem } from '../api/browse';
import { Artwork } from './Tiles';

vi.mock('../api/browse', () => ({
  cachedPoster: vi.fn(() => new Promise(() => {})),
}));

it('asks for the small poster copy in tiles and the full one elsewhere', () => {
  const item = { title: 'Film', posterPath: '/posters/a.jpg' } as BrowseItem;
  render(<Artwork item={item} tile />);
  expect(cachedPoster).toHaveBeenLastCalledWith(item.posterPath, true);
  render(<Artwork item={item} />);
  expect(cachedPoster).toHaveBeenLastCalledWith(item.posterPath, undefined);
});
