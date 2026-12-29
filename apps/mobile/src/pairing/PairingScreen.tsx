import React, { useState } from 'react';
import { Platform, ScrollView, Text, TextInput } from 'react-native';
import type { Tv } from '../discovery/tv';
import { savePairing, type Pairing } from '../secureStorage';
import { strings } from '../strings';
import { Button } from '../ui/Button';
import { styles } from '../ui/theme';
import { grouped, pair, PairingError, parseQr, type Proof } from './pair';
import { errorCode, tls } from './tls';

type Step =
  | { name: 'choose' }
  | { name: 'compare'; fingerprint: string }
  | { name: 'code'; fingerprint: string };

const deviceName = () =>
  String((Platform.constants as { Model?: string })?.Model ?? 'Android phone')
    .trim()
    .slice(0, 64);

export function PairingScreen({
  tv,
  onPaired,
  onBack,
}: {
  tv: Tv;
  onPaired: (pairing: Pairing) => void;
  onBack: () => void;
}) {
  const [step, setStep] = useState<Step>({ name: 'choose' });
  const [code, setCode] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function run(work: () => Promise<void>) {
    setBusy(true);
    setError('');
    try {
      await work();
    } catch (reason) {
      if (reason instanceof PairingError) {
        setError(strings.pairingProblems[reason.problem]);
        // The fingerprint no longer applies to what answers.
        if (reason.problem === 'certificate') setStep({ name: 'choose' });
      } else if (errorCode(reason) === 'camera_denied') {
        setError(strings.cameraDenied);
      } else if (errorCode(reason) === 'certificate') {
        setError(strings.pairingProblems.certificate);
      } else if (errorCode(reason) === 'scan') {
        setError(strings.scanFailed);
      } else if (reason instanceof Error && reason.message) {
        setError(reason.message);
      } else {
        setError(strings.pairingProblems.network);
      }
    } finally {
      setBusy(false);
    }
  }

  async function exchange(fingerprint: string, proof: Proof) {
    const deviceToken = await pair(tv, fingerprint, deviceName(), proof);
    const pairing = {
      deviceToken,
      certificateFingerprint: fingerprint,
      tlsName: tv.host,
      tvName: tv.name,
    };
    await savePairing(pairing);
    onPaired(pairing);
  }

  const scan = () =>
    run(async () => {
      const text = await tls.scanQr(strings.scanPrompt);
      if (text === null) return;
      const qr = parseQr(text);
      if (!qr) {
        setError(strings.notOurQr);
        return;
      }
      await exchange(qr.fingerprint, { qr_secret: qr.qrSecret });
    });

  const compare = () =>
    run(async () => {
      const fingerprint = await tls.probe(tv);
      setStep({ name: 'compare', fingerprint });
    });

  return (
    <ScrollView
      style={styles.screen}
      contentContainerStyle={styles.content}
      keyboardShouldPersistTaps="handled"
    >
      <Text accessibilityRole="header" style={styles.heading}>
        {strings.pairWith(tv.name)}
      </Text>
      {error !== '' && (
        <Text accessibilityRole="alert" style={styles.text}>
          {error}
        </Text>
      )}
      {busy && (
        <Text accessibilityLiveRegion="polite" style={styles.muted}>
          {strings.working}
        </Text>
      )}
      {step.name === 'choose' && (
        <>
          <Text style={styles.text}>{strings.openOnTv}</Text>
          <Button title={strings.scanQr} onPress={scan} disabled={busy} />
          <Button
            title={strings.typeCode}
            onPress={compare}
            disabled={busy}
            secondary
          />
        </>
      )}
      {step.name === 'compare' && (
        <>
          <Text style={styles.text}>{strings.compareFingerprint}</Text>
          <Text selectable style={styles.text}>
            {grouped(step.fingerprint)}
          </Text>
          <Button
            title={strings.fingerprintMatches}
            onPress={() => {
              setError('');
              setStep({ name: 'code', fingerprint: step.fingerprint });
            }}
          />
          <Button
            title={strings.fingerprintDiffers}
            onPress={() => {
              setStep({ name: 'choose' });
              setError(strings.fingerprintMismatch);
            }}
            secondary
          />
        </>
      )}
      {step.name === 'code' && (
        <>
          <Text style={styles.text}>{strings.enterCode}</Text>
          <TextInput
            accessibilityLabel={strings.codeLabel}
            keyboardType="number-pad"
            maxLength={6}
            value={code}
            onChangeText={text => setCode(text.replace(/\D/g, ''))}
            style={[styles.card, styles.heading]}
          />
          <Button
            title={strings.pairButton}
            disabled={busy || code.length !== 6}
            onPress={() => run(() => exchange(step.fingerprint, { code }))}
          />
        </>
      )}
      <Button title={strings.back} onPress={onBack} secondary />
    </ScrollView>
  );
}
