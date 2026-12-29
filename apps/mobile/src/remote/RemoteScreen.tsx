import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  BackHandler,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  Vibration,
  View,
} from 'react-native';
import { ListsScreen } from '../library/ListsScreen';
import { LibraryScreen } from '../library/LibraryScreen';
import { QueueScreen } from '../library/QueueScreen';
import { TitleDetail } from '../library/TitleDetail';
import type { TitleRef } from '../library/types';
import type { Endpoint, Response, Song } from '../pairing/tls';
import { tls } from '../pairing/tls';
import { ShareScreen } from '../share/ShareScreen';
import type { Pairing } from '../secureStorage';
import { strings } from '../strings';
import { colors, styles, TOUCH } from '../ui/theme';
import type { Call } from './api';
import { follow } from './live';
import { time, type Track, type TvState } from './state';

const VIBRATION_MS = 15;
const VOLUME_STEP = 5;
/** How often a held arrow repeats. Enter and Back never do. */
export const REPEAT_MS = 200;

/** A button of the remote: at least 48 dp, named, with a haptic tick. */
function Key({
  label,
  text = label,
  onPress,
  disabled,
  selected,
  repeats,
}: {
  label: string;
  text?: string;
  onPress: () => void;
  disabled?: boolean;
  /** Set for the choices of a list. */
  selected?: boolean;
  repeats?: boolean;
}) {
  const repeat = useRef<ReturnType<typeof setInterval>>(undefined);
  const stop = () => clearInterval(repeat.current);
  useEffect(() => () => clearInterval(repeat.current), []);
  const press = () => {
    Vibration.vibrate(VIBRATION_MS);
    onPress();
  };
  return (
    <Pressable
      accessibilityRole={selected === undefined ? 'button' : 'radio'}
      accessibilityLabel={label}
      accessibilityState={{ disabled: !!disabled, checked: selected }}
      disabled={disabled}
      onPress={press}
      onLongPress={
        repeats
          ? () => {
              press();
              repeat.current = setInterval(press, REPEAT_MS);
            }
          : undefined
      }
      onPressOut={stop}
      style={[
        styles.button,
        styles.secondary,
        remote.key,
        disabled && styles.disabled,
      ]}
    >
      <Text style={[styles.buttonText, styles.secondaryText]}>
        {selected ? `✓ ${text}` : text}
      </Text>
    </Pressable>
  );
}

function TrackList({
  title,
  tracks,
  selected,
  off,
  onSelect,
}: {
  title: string;
  tracks: Track[];
  selected: string | null;
  /** Offers to turn the list off. */
  off?: boolean;
  onSelect: (id: string | null) => void;
}) {
  const choices: { id: string | null; label: string }[] = off
    ? [{ id: null, label: strings.off }, ...tracks]
    : tracks;
  return (
    <View accessibilityRole="radiogroup" style={remote.group}>
      <Text accessibilityRole="header" style={styles.text}>
        {title}
      </Text>
      {choices.map(track => (
        <Key
          key={track.id ?? 'off'}
          label={`${title}: ${track.label}`}
          text={track.label}
          selected={track.id === selected}
          onPress={() => onSelect(track.id)}
        />
      ))}
    </View>
  );
}

const TABS = ['remote', 'library', 'lists', 'queue', 'share'] as const;

export function RemoteScreen({
  tv,
  pairing,
  onLost,
  onForget,
}: {
  tv: Endpoint;
  pairing: Pairing;
  /** The connection cannot be restored here: search for the TV again. */
  onLost: () => void;
  onForget: () => void;
}) {
  const [state, setState] = useState<TvState | null>(null);
  /** The last profile seen: kept through a reconnect. */
  const [profile, setProfile] = useState<TvState['active_profile_id']>();
  const [connected, setConnected] = useState(false);
  const [error, setError] = useState('');
  const [tab, setTab] = useState<(typeof TABS)[number]>('remote');
  const [title, setTitle] = useState<TitleRef | null>(null);
  const lost = useRef(onLost);
  useEffect(() => {
    lost.current = onLost;
  }, [onLost]);

  useEffect(
    () =>
      follow(tv, pairing, {
        onState: next => {
          setState(next);
          if (next) setProfile(next.active_profile_id);
          setConnected(true);
        },
        onReconnecting: () => setConnected(false),
        onReset: () => {
          setState(null);
          setTitle(null);
        },
        onLost: () => lost.current(),
      }),
    [tv, pairing],
  );

  /** Reads an answer of the TV; a refusal throws with the reason it gave. */
  const answer = useCallback(<T,>(response: Response): T => {
    if (response.status === 401) lost.current();
    if (response.status >= 400) {
      let reason: string | undefined;
      try {
        reason = JSON.parse(response.body).error.message;
      } catch {
        // An answer without the API's error body.
      }
      throw new Error(reason ?? strings.commandFailed);
    }
    return (response.body ? JSON.parse(response.body) : null) as T;
  }, []);
  const upload = useCallback(
    async (song: Song) => {
      let response;
      try {
        response = await tls.uploadSong(
          tv,
          pairing.certificateFingerprint,
          pairing.deviceToken,
          song,
        );
      } catch {
        throw new Error(strings.uploadInterrupted);
      }
      answer(response);
    },
    [tv, pairing, answer],
  );
  /** A request to the TV; a refusal throws with the reason it gave. */
  const call = useCallback<Call>(
    async <T,>(method: string, path: string, body?: object): Promise<T> => {
      let response;
      try {
        response = await tls.request(
          tv,
          pairing.certificateFingerprint,
          method,
          '/api/v1' + path,
          pairing.deviceToken,
          body ? JSON.stringify(body) : null,
        );
      } catch {
        throw new Error(strings.commandFailed);
      }
      return answer<T>(response);
    },
    [tv, pairing, answer],
  );
  const send = useCallback(
    async (method: string, path: string, body?: object) => {
      setError('');
      try {
        await call(method, path, body);
      } catch (reason) {
        setError((reason as Error).message);
      }
    },
    [call],
  );

  // Android's back button closes a title first.
  useEffect(() => {
    if (!title) return;
    const back = BackHandler.addEventListener('hardwareBackPress', () => {
      setTitle(null);
      return true;
    });
    return () => back.remove();
  }, [title]);

  const playback = state?.playback;
  const progress = state?.progress;
  const loaded = !!playback && playback.state !== 'idle';
  const duration = progress?.duration_ms ?? null;
  const position = progress?.position_ms ?? 0;
  const seek = (delta: number) =>
    send('PUT', '/playback/position', {
      position_ms: Math.round(
        Math.min(Math.max(position + delta, 0), duration ?? position + delta),
      ),
    });
  const volume = (delta: number) =>
    send('PUT', '/volume', {
      volume: Math.min(Math.max((playback?.volume ?? 0) + delta, 0), 100),
    });
  const arrow = (key: 'up' | 'down' | 'left' | 'right', symbol: string) => (
    <Key
      label={strings.keys[key]}
      text={symbol}
      repeats
      disabled={!connected}
      onPress={() => void send('POST', '/navigation', { key })}
    />
  );
  const press = (key: 'enter' | 'back') => (
    <Key
      label={strings.keys[key]}
      disabled={!connected}
      onPress={() => void send('POST', '/navigation', { key })}
    />
  );

  return (
    <ScrollView style={styles.screen} contentContainerStyle={styles.content}>
      <Text accessibilityRole="header" style={styles.heading}>
        {pairing.tvName}
      </Text>
      <Text accessibilityLiveRegion="polite" style={styles.muted}>
        {connected ? strings.connected : strings.reconnecting}
      </Text>
      {error !== '' && (
        <Text accessibilityRole="alert" style={styles.text}>
          {error}
        </Text>
      )}

      <View accessibilityRole="radiogroup" style={remote.row}>
        {TABS.map(name => (
          <Key
            key={name}
            label={strings.tabs[name]}
            selected={tab === name}
            onPress={() => {
              setTab(name);
              setTitle(null);
            }}
          />
        ))}
      </View>

      {/* Unmounted while disconnected or between profiles, so that nothing
          of another profile stays on screen. */}
      {tab !== 'remote' && state && connected && (
        <View key={state.active_profile_id} style={remote.group}>
          {title ? (
            <TitleDetail
              call={call}
              title={title}
              changes={state.changes ?? 0}
              onClose={() => setTitle(null)}
            />
          ) : null}
          {/* Kept mounted behind a title, to keep its pages and search. */}
          <View style={title ? remote.hidden : remote.group}>
            {tab === 'library' && (
              <LibraryScreen
                call={call}
                profile={state.active_profile_id}
                changes={state.changes ?? 0}
                onOpen={setTitle}
              />
            )}
            {tab === 'lists' && (
              <ListsScreen
                call={call}
                profile={state.active_profile_id}
                changes={state.changes ?? 0}
                onOpen={setTitle}
              />
            )}
            {tab === 'queue' && (
              <QueueScreen
                call={call}
                entries={state.entries}
                changes={state.changes ?? 0}
              />
            )}
          </View>
        </View>
      )}

      {/* Stays mounted, so an upload keeps its progress on other tabs. */}
      <View
        key={`share-${profile}`}
        style={tab === 'share' ? remote.group : remote.hidden}
      >
        <ShareScreen call={call} upload={upload} connected={connected} />
      </View>

      {tab === 'remote' && (
        <>
          <View style={styles.card}>
            <Text accessibilityLiveRegion="polite" style={styles.text}>
              {state?.media?.title ?? strings.nothingPlaying}
            </Text>
            {loaded && (
              <>
                <Text accessibilityLiveRegion="polite" style={styles.muted}>
                  {strings.playbackState[playback.state]}
                </Text>
                <View
                  accessible
                  accessibilityRole="progressbar"
                  accessibilityLabel={strings.progress}
                  accessibilityValue={{
                    text: duration
                      ? strings.positionOf(time(position), time(duration))
                      : time(position),
                  }}
                >
                  {duration !== null && (
                    <View style={remote.bar}>
                      <View
                        style={[
                          remote.filled,
                          {
                            width: `${Math.min(100, (100 * position) / duration)}%`,
                          },
                        ]}
                      />
                    </View>
                  )}
                  <Text style={styles.muted}>
                    {time(position)}
                    {duration !== null && ` / ${time(duration)}`}
                  </Text>
                </View>
              </>
            )}
          </View>

          <View style={remote.row}>
            <Key
              label={strings.back10}
              text="−10 s"
              disabled={!connected || !loaded}
              onPress={() => void seek(-10_000)}
            />
            <Key
              label={
                playback?.state === 'playing' ? strings.pause : strings.play
              }
              disabled={!connected || (!loaded && !state?.entries.length)}
              onPress={() =>
                void send(
                  'POST',
                  playback?.state === 'playing'
                    ? '/playback/pause'
                    : '/playback/play',
                )
              }
            />
            <Key
              label={strings.forward10}
              text="+10 s"
              disabled={!connected || !loaded}
              onPress={() => void seek(10_000)}
            />
            <Key
              label={strings.stop}
              disabled={!connected || !loaded}
              onPress={() => void send('POST', '/playback/stop')}
            />
          </View>
          <View style={remote.row}>
            <Key
              label={strings.volumeDown}
              text="−"
              disabled={!connected}
              onPress={() => void volume(-VOLUME_STEP)}
            />
            <Text accessibilityLiveRegion="polite" style={styles.text}>
              {strings.volume(playback?.volume)}
            </Text>
            <Key
              label={strings.volumeUp}
              text="+"
              disabled={!connected}
              onPress={() => void volume(VOLUME_STEP)}
            />
          </View>

          <View style={remote.row}>{arrow('up', '▲')}</View>
          <View style={remote.row}>
            {arrow('left', '◀')}
            {press('enter')}
            {arrow('right', '▶')}
          </View>
          <View style={remote.row}>{arrow('down', '▼')}</View>
          <View style={remote.row}>{press('back')}</View>

          {state?.tracks.status === 'ready' && (
            <>
              {state.tracks.audio_tracks.length > 0 && (
                <TrackList
                  title={strings.audio}
                  tracks={state.tracks.audio_tracks}
                  selected={state.tracks.audio_track_id}
                  onSelect={id =>
                    void send('PUT', '/playback/audio-track', { track_id: id })
                  }
                />
              )}
              {state.tracks.subtitle_tracks.length > 0 && (
                <TrackList
                  title={strings.subtitles}
                  tracks={state.tracks.subtitle_tracks}
                  selected={state.tracks.subtitle_track_id}
                  off
                  onSelect={id =>
                    void send('PUT', '/playback/subtitle-track', {
                      track_id: id,
                    })
                  }
                />
              )}
            </>
          )}
        </>
      )}

      <Key label={strings.forgetTv} onPress={onForget} />
    </ScrollView>
  );
}

const remote = StyleSheet.create({
  row: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'center',
    alignItems: 'center',
    gap: 12,
  },
  group: { gap: 8 },
  hidden: { display: 'none' },
  key: { minWidth: TOUCH * 1.5 },
  bar: { height: 4, backgroundColor: colors.background, marginVertical: 8 },
  filled: { height: 4, backgroundColor: colors.accent },
});
