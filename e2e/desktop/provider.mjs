// Recorded TMDB responses for the fixtures, put in the app's response cache:
// recognition and correction then run without a network or an API key.
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { ffmpeg } from './fixtures.mjs';

const API = 'https://api.themoviedb.org/3';

const film = (id, title, year, certification) => ({
  [`/movie/${id}?append_to_response=release_dates`]: {
    id,
    title,
    release_date: `${year}-01-01`,
    overview: `About ${title}.`,
    genres: [{ name: 'Drama' }],
    release_dates: {
      results: [{ iso_3166_1: 'US', release_dates: [{ certification }] }],
    },
    // Already in the poster cache, so nothing is downloaded.
    poster_path: '/fixture.jpg',
  },
});

const found = (catalogue, query, id, title, year) => ({
  [`/search/${catalogue}?query=${query}`]: {
    results: [{ id, title, release_date: `${year}-01-01` }],
  },
});

const episode = (number, name) => ({
  [`/tv/2001/season/1/episode/${number}`]: { id: 3000 + number, name },
});

const RESPONSES = {
  ...found('movie', 'Arrival&year=2016', 1001, 'Arrival', 2016),
  ...film(1001, 'Arrival', 2016, 'G'),
  ...found('movie', 'Paprika&year=2006', 1002, 'Paprika', 2006),
  ...film(1002, 'Paprika', 2006, 'R'),
  // What an admin finds by searching for another title.
  ...found('movie', 'Premier+Contact', 1003, 'Premier Contact', 2016),
  ...film(1003, 'Premier Contact', 2016, 'G'),
  ...found('tv', 'The+Show', 2001, 'The Show', 2020),
  '/tv/2001?append_to_response=content_ratings': {
    id: 2001,
    name: 'The Show',
    genres: [{ name: 'Comedy' }],
    content_ratings: { results: [{ iso_3166_1: 'US', rating: 'TV-G' }] },
  },
  ...episode(1, 'Pilot'),
  ...episode(2, 'Second'),
};

/**
 * The app asks TMDB only with a key, and anything not recorded here goes to a
 * closed proxy port: it fails as an unreachable provider does.
 */
export const PROVIDER_ENV = {
  TMDB_API_KEY: 'recorded-responses',
  HTTPS_PROXY: 'http://127.0.0.1:9',
  NO_PROXY: '127.0.0.1',
};

export function recordProvider(home) {
  const data = join(home, '.local/share/com.salokino.desktop');
  ffmpeg(join(data, 'posters', 'fixture.jpg'), [
    '-f',
    'lavfi',
    '-i',
    'color=c=orange:size=200x300',
    '-frames:v',
    '1',
  ]);
  const db = new DatabaseSync(join(data, 'library.db'));
  db.exec('PRAGMA busy_timeout = 5000');
  const insert = db.prepare(
    'INSERT OR REPLACE INTO tmdb_response (request, body) VALUES (?, ?)',
  );
  for (const [path, body] of Object.entries(RESPONSES))
    insert.run(API + path, JSON.stringify(body));
  db.close();
}
