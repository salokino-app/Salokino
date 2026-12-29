import React, { useState } from 'react';
import { StyleSheet, Text, TextInput, View } from 'react-native';
import { onUploadProgress, tls, type Song } from '../pairing/tls';
import type { Call } from '../remote/api';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { colors, styles } from '../ui/theme';

/** The largest song the TV accepts (api-reference.md). */
export const MAX_SONG = 100 * 1024 * 1024;

export function ShareScreen({
  call,
  upload,
  connected,
}: {
  call: Call;
  upload: (song: Song) => Promise<void>;
  connected: boolean;
}) {
  const [url, setUrl] = useState('');
  const [sending, setSending] = useState<{ name: string; percent: number }>();
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState('');

  const run = async (work: () => Promise<string>) => {
    setBusy(true);
    setOutcome('');
    try {
      setOutcome(await work());
    } catch (error) {
      setOutcome((error as Error).message);
    } finally {
      setBusy(false);
    }
  };

  const sendLink = () =>
    run(async () => {
      await call('POST', '/share/link', { url: url.trim() });
      return strings.sent;
    });

  const sendSong = () =>
    run(async () => {
      let song: Song | null;
      try {
        song = await tls.pickAudio();
      } catch {
        return strings.pickerFailed;
      }
      if (!song) return '';
      if (song.size > MAX_SONG) return strings.songTooLarge;
      const { name } = song;
      setSending({ name, percent: 0 });
      const stop = onUploadProgress(percent => setSending({ name, percent }));
      try {
        await upload(song);
      } finally {
        stop();
        setSending(undefined);
      }
      return strings.sent;
    });

  return (
    <View style={share.column}>
      <Text accessibilityRole="header" style={styles.text}>
        {strings.videoLink}
      </Text>
      <Text style={styles.muted}>{strings.linkHelp}</Text>
      <TextInput
        accessibilityLabel={strings.videoLink}
        placeholder="https://"
        placeholderTextColor={colors.muted}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        value={url}
        onChangeText={setUrl}
        style={[styles.card, styles.text]}
      />
      <Button
        title={strings.sendLink}
        disabled={!connected || busy || url.trim() === ''}
        onPress={() => void sendLink()}
      />
      <Text style={styles.muted}>{strings.songHelp}</Text>
      <Button
        title={strings.chooseSong}
        disabled={!connected || busy}
        onPress={() => void sendSong()}
      />
      {sending && (
        <View
          accessible
          accessibilityRole="progressbar"
          accessibilityLabel={strings.uploadProgress}
          accessibilityValue={{ min: 0, max: 100, now: sending.percent }}
        >
          <Text style={styles.text}>{strings.uploading(sending.name)}</Text>
          <Text style={styles.muted}>{strings.percent(sending.percent)}</Text>
        </View>
      )}
      <Text accessibilityLiveRegion="polite" style={styles.text}>
        {outcome}
      </Text>
    </View>
  );
}

const share = StyleSheet.create({ column: { gap: 12 } });
