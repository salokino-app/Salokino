import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import { authSignIn, authSignOut, authStatus } from '../api/auth';
import {
  correctionChoose,
  correctionGet,
  correctionReset,
  correctionSave,
  correctionSearch,
  type Candidate,
  type Catalogue,
  type Correction,
} from '../api/correction';
import { AGE_LEVELS, ageLabel } from '../api/parental';
import { TextField } from '../input/TextField';
import { useNotice } from '../lists/useNotice';

/**
 * Lets an admin choose another match for a video or type its information. It
 * asks the admin PIN first and ends the session when left.
 */
export function CorrectionScreen({
  fileId,
  onBack,
}: {
  fileId: number;
  onBack: () => void;
}) {
  const [signedIn, setSignedIn] = useState<boolean>();
  const [pin, setPin] = useState('');
  const [attempt, setAttempt] = useState(0);
  const [error, setError] = useState('');
  const { notice, announce, fail } = useNotice();

  useEffect(() => {
    authStatus()
      .then(status => setSignedIn(status.signedIn))
      .catch(fail);
    return () => {
      void authSignOut()?.catch(() => {});
    };
  }, [fail]);

  const signIn = (value: string) =>
    authSignIn(value)
      .then(() => setSignedIn(true))
      .catch((reason: unknown) => {
        setPin('');
        setAttempt(n => n + 1);
        setError((reason as { message?: string }).message ?? String(reason));
      });

  return (
    <section className="settings" aria-label="Correct information">
      <h1>Correct information</h1>
      <button type="button" data-nav-id="correction-back" onClick={onBack}>
        Back
      </button>
      {signedIn === false && (
        <TextField
          label="Admin PIN"
          kind="pin"
          value={pin}
          onChange={setPin}
          onConfirm={value => void signIn(value)}
          attempt={attempt}
          error={error}
          defaultFocus
        />
      )}
      {signedIn && <Editor fileId={fileId} announce={announce} fail={fail} />}
      <Announcer {...notice} className="settings__status" />
    </section>
  );
}

function Editor({
  fileId,
  announce,
  fail,
}: {
  fileId: number;
  announce: (message: string) => void;
  fail: (reason: unknown) => void;
}) {
  const [current, setCurrent] = useState<Correction>();
  // Remounts the form with the stored values after each change.
  const [version, setVersion] = useState(0);
  const refresh = useCallback(() => {
    correctionGet(fileId)
      .then(next => {
        setCurrent(next);
        setVersion(n => n + 1);
      })
      .catch(fail);
  }, [fileId, fail]);
  useEffect(refresh, [refresh]);
  const done = (message: string) => () => {
    announce(message);
    refresh();
  };

  if (!current) return null;
  return (
    <>
      <p>File: {current.fileName}</p>
      <p>
        {current.provenance ?? 'Not recognised'}
        {current.certification &&
          ` · Rated ${current.certification} (${current.certificationRegion})`}
        {current.edited.length > 0 &&
          ` · Typed by an admin: ${current.edited.join(', ')}`}
      </p>
      <Search
        key={'search-' + fileId}
        fileId={fileId}
        current={current}
        announce={announce}
        fail={fail}
        onChosen={done('Match saved.')}
      />
      <Form
        key={version}
        current={current}
        onSave={edit =>
          void correctionSave(fileId, edit)
            .then(done('Information saved.'))
            .catch(fail)
        }
      />
      {current.corrected && (
        <button
          type="button"
          onClick={() =>
            void correctionReset(fileId)
              .then(done('Correction removed.'))
              .catch(fail)
          }
        >
          Remove the correction
        </button>
      )}
    </>
  );
}

function Search({
  fileId,
  current,
  announce,
  fail,
  onChosen,
}: {
  fileId: number;
  current: Correction;
  announce: (message: string) => void;
  fail: (reason: unknown) => void;
  onChosen: () => void;
}) {
  const [catalogue, setCatalogue] = useState<Catalogue>(
    current.episode === null ? 'movie' : 'tv',
  );
  const [query, setQuery] = useState(current.searchTitle);
  const [season, setSeason] = useState(String(current.season ?? 1));
  const [episode, setEpisode] = useState(String(current.episode ?? 1));
  const [results, setResults] = useState<{
    catalogue: Catalogue;
    candidates: Candidate[];
  }>();

  if (!current.canSearch)
    return <p>Searching needs TMDB: set TMDB_API_KEY. You can still edit.</p>;

  const search = () =>
    void correctionSearch(catalogue, query)
      .then(candidates => {
        setResults({ catalogue, candidates });
        announce(
          candidates.length === 0
            ? 'No result. Try another title.'
            : `${candidates.length} results.`,
        );
      })
      .catch(fail);
  const choose = (candidate: Candidate) => {
    const numbers =
      results!.catalogue === 'tv'
        ? { season: Number(season), episode: Number(episode) }
        : null;
    if (numbers && !(numbers.season >= 0 && numbers.episode > 0)) {
      announce('Type the season and episode numbers.');
      return;
    }
    void correctionChoose(fileId, candidate.tmdbId, numbers)
      .then(() => {
        setResults(undefined);
        onChosen();
      })
      .catch(fail);
  };

  return (
    <section aria-label="Find the right title">
      <h2>Find the right title</h2>
      <div role="group" aria-label="Kind of title">
        {(['movie', 'tv'] as const).map(value => (
          <button
            key={value}
            type="button"
            aria-pressed={value === catalogue}
            onClick={() => setCatalogue(value)}
          >
            {value === catalogue ? '✓ ' : ''}
            {value === 'movie' ? 'Film' : 'Series'}
          </button>
        ))}
      </div>
      <TextField label="Search title" value={query} onChange={setQuery} />
      {catalogue === 'tv' && (
        <>
          <TextField label="Season" value={season} onChange={setSeason} />
          <TextField label="Episode" value={episode} onChange={setEpisode} />
        </>
      )}
      <button type="button" onClick={search}>
        Search
      </button>
      {results?.candidates.length === 0 && <p>No result.</p>}
      <ul>
        {results?.candidates.map(candidate => (
          <li key={candidate.tmdbId}>
            <button type="button" onClick={() => choose(candidate)}>
              {candidate.title}
              {candidate.year && ` (${candidate.year})`}
            </button>
            {candidate.overview && <p>{candidate.overview}</p>}
          </li>
        ))}
      </ul>
      {results && results.candidates.length > 0 && <p>Results from TMDB.</p>}
    </section>
  );
}

function Form({
  current,
  onSave,
}: {
  current: Correction;
  onSave: (edit: {
    title: string;
    year: number | null;
    summary: string | null;
    ageRating: number | null;
  }) => void;
}) {
  const [title, setTitle] = useState(current.title ?? current.searchTitle);
  const [year, setYear] = useState(String(current.year ?? ''));
  const [summary, setSummary] = useState(current.summary ?? '');
  const [age, setAge] = useState(current.ageRating);

  return (
    <section aria-label="Edit information">
      <h2>Edit information</h2>
      <TextField label="Title" value={title} onChange={setTitle} />
      <TextField label="Year" value={year} onChange={setYear} />
      <TextField label="Summary" value={summary} onChange={setSummary} />
      <div role="group" aria-label="Age rating">
        {[null, ...AGE_LEVELS].map(level => (
          <button
            key={String(level)}
            type="button"
            aria-pressed={level === age}
            onClick={() => setAge(level)}
          >
            {level === age ? '✓ ' : ''}
            {level === null ? 'Unrated' : ageLabel(level)}
          </button>
        ))}
      </div>
      <button
        type="button"
        onClick={() =>
          onSave({
            title,
            year: year.trim() ? Number(year) || 0 : null,
            summary: summary || null,
            ageRating: age,
          })
        }
      >
        Save information
      </button>
    </section>
  );
}
