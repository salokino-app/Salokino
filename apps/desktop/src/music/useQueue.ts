import { useEffect, useState } from 'react';
import {
  onQueueChanged,
  onQueueNotice,
  queueState,
  type QueueView,
} from '../api/queue';

export function useQueue() {
  const [queue, setQueue] = useState<QueueView | null>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  useEffect(() => {
    let active = true;
    let latest = 0;
    const read = () => {
      const request = ++latest;
      queueState()
        .then(next => {
          if (active && request === latest) setQueue(next ?? null);
        })
        .catch(() => {});
    };
    const subscriptions = [
      onQueueChanged(read),
      onQueueNotice(message => setNotice(n => ({ id: n.id + 1, message }))),
    ];
    read();
    return () => {
      active = false;
      subscriptions.forEach(s => {
        void s.then(stop => stop()).catch(() => {});
      });
    };
  }, []);
  return { queue, notice };
}
