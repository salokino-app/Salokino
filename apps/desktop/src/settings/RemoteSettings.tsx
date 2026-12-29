import { useCallback, useEffect, useRef, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  onDevicesChanged,
  pairingClose,
  pairingOpen,
  remoteDevices,
  remoteStatus,
  revokeDevice,
  type Device,
  type PairingWindow,
  type RemoteStatus,
} from '../api/remote';
import { errorMessage } from '../api/secrets';
import { useModalDialog } from '../nav/useModalDialog';
import { FormDialog } from './FormDialog';

/** The fingerprint in groups of four, to compare with the phone. */
export const grouped = (fingerprint: string) =>
  (fingerprint.toUpperCase().match(/.{1,4}/g) ?? []).join(' ');

const day = (time: string) => new Date(time).toLocaleDateString('en');

/** The open pairing window: the QR code, and the code to type without it. */
function PairingDialog({
  window,
  onClose,
}: {
  window: PairingWindow;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { show, close } = useModalDialog(dialog);
  useEffect(() => {
    if (!dialog.current?.open) show();
  }, [show]);
  useEffect(() => {
    const timer = setTimeout(onClose, window.expiresInSeconds * 1000);
    return () => clearTimeout(timer);
  }, [window, onClose]);
  const size = window.qr.rows.length;
  // The quiet zone of four modules that scanners expect.
  const box = `-4 -4 ${size + 8} ${size + 8}`;

  return (
    <dialog
      ref={dialog}
      className="a11y__dialog pairing"
      aria-label="Pair a phone"
      onClose={onClose}
    >
      <h2>Pair a phone</h2>
      <p>
        Scan this code with the Salokino app on your phone within{' '}
        {Math.round(window.expiresInSeconds / 60)} minutes.
      </p>
      <svg
        className="pairing__qr"
        viewBox={box}
        role="img"
        aria-label="Pairing QR code"
        shapeRendering="crispEdges"
      >
        <rect x="-4" y="-4" width={size + 8} height={size + 8} fill="#fff" />
        <path
          fill="#000"
          d={window.qr.rows
            .flatMap((row, y) =>
              [...row].map((module, x) =>
                module === '1' ? `M${x} ${y}h1v1h-1z` : '',
              ),
            )
            .join('')}
        />
      </svg>
      <p>
        Without the camera, compare this fingerprint with the one on the phone,
        then type the code.
      </p>
      <p className="pairing__fingerprint">{grouped(window.fingerprint)}</p>
      <p className="pairing__code">
        Code: <strong>{window.code.split('').join(' ')}</strong>
      </p>
      <div className="a11y__actions">
        <button
          type="button"
          onClick={() => {
            close();
            onClose();
          }}
        >
          Close
        </button>
      </div>
    </dialog>
  );
}

/** Phones that can control this TV. Admins only. */
export function RemoteSettings() {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const [devices, setDevices] = useState<Device[]>([]);
  const [pairing, setPairing] = useState<PairingWindow | null>(null);
  const [revoking, setRevoking] = useState<Device | null>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = useCallback(
    (message: string) =>
      setNotice(previous => ({ id: previous.id + 1, message })),
    [],
  );
  const known = useRef<number[] | null>(null);

  const refresh = useCallback(() => {
    remoteDevices()
      .then(next => {
        setDevices(next);
        const added = next.find(
          device => known.current && !known.current.includes(device.id),
        );
        known.current = next.map(device => device.id);
        if (added) {
          // The window is used up.
          setPairing(null);
          announce(`${added.name} is paired.`);
        }
      })
      .catch((reason: unknown) => announce(errorMessage(reason)));
  }, [announce]);

  useEffect(() => {
    remoteStatus()
      .then(setStatus)
      .catch((reason: unknown) => announce(errorMessage(reason)));
    const changed = onDevicesChanged(refresh);
    refresh();
    return () => {
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [refresh, announce]);

  const closePairing = useCallback(() => {
    setPairing(null);
    void pairingClose().catch(() => {});
  }, []);

  return (
    <section aria-label="Phone remote">
      <h3>Phone remote</h3>
      {status?.error && (
        <p role="alert">The phone remote is unavailable: {status.error}</p>
      )}
      {status?.name && (
        <>
          <p>
            Phones on this network reach this media centre as {status.name},
            port {status.port}.
          </p>
          <button
            type="button"
            onClick={() =>
              void pairingOpen()
                .then(setPairing)
                .catch((reason: unknown) => announce(errorMessage(reason)))
            }
          >
            Pair a phone
          </button>
        </>
      )}
      {devices.length === 0 ? (
        <p>No phone is paired.</p>
      ) : (
        <ul>
          {devices.map(device => (
            <li key={device.id}>
              {device.name}, paired {day(device.pairedAt)}
              {device.lastSeenAt &&
                `, last seen ${day(device.lastSeenAt)}`}{' '}
              <button
                type="button"
                aria-label={`Revoke ${device.name}`}
                onClick={() => setRevoking(device)}
              >
                Revoke
              </button>
            </li>
          ))}
        </ul>
      )}
      {pairing && <PairingDialog window={pairing} onClose={closePairing} />}
      {revoking && (
        <FormDialog
          title={`Revoke ${revoking.name}?`}
          description="This phone is disconnected. Pair it again to give it access."
          submitLabel="Revoke"
          onClose={() => setRevoking(null)}
          onSubmit={async () => {
            await revokeDevice(revoking.id);
            announce(`${revoking.name} is revoked.`);
            refresh();
          }}
        />
      )}
      <Announcer {...notice} className="settings__status" />
    </section>
  );
}
