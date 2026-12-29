import { useEffect, useState } from 'react';
import { libraryImage } from '../api/music';

/** Cached artwork, or the first letter of `name` when there is none. */
export function Cover({
  imageKey,
  name,
}: {
  imageKey: string | null;
  name: string;
}) {
  return <Image key={imageKey ?? ''} imageKey={imageKey} name={name} />;
}

function Image({ imageKey, name }: { imageKey: string | null; name: string }) {
  const [url, setUrl] = useState('');
  useEffect(() => {
    if (!imageKey) return;
    let active = true;
    let created: string | undefined;
    libraryImage(imageKey)
      .then(bytes => {
        if (!active) return;
        created = URL.createObjectURL(new Blob([bytes]));
        setUrl(created);
      })
      .catch(() => {});
    return () => {
      active = false;
      if (created) URL.revokeObjectURL(created);
    };
  }, [imageKey]);
  return (
    <span className="artwork music-cover" aria-hidden="true">
      {url ? (
        <img src={url} alt="" onError={() => setUrl('')} />
      ) : (
        <span>{name.slice(0, 1)}</span>
      )}
    </span>
  );
}
