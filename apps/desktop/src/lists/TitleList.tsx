import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import type { ListItem, MediaRef } from '../api/lists';
import { itemName, MediaRow } from './MediaRow';
import { useNotice } from './useNotice';

/** Favourites or the watchlist: titles that can be opened or taken off. */
export function TitleList({
  name,
  load,
  remove,
  onOpen,
}: {
  name: string;
  load: () => Promise<ListItem[]>;
  remove: (media: MediaRef) => Promise<void>;
  onOpen: (item: ListItem) => void;
}) {
  const [items, setItems] = useState<ListItem[]>();
  const { notice, announce, fail } = useNotice();
  const refresh = useCallback(() => {
    load().then(setItems).catch(fail);
  }, [load, fail]);
  useEffect(refresh, [refresh]);

  return (
    <section aria-label={name}>
      {items?.length === 0 && <p>{name} is empty.</p>}
      <ul className="media-list">
        {items?.map(item => {
          const id = `${item.mediaKind}-${item.mediaId}`;
          return (
            <MediaRow
              key={id}
              item={item}
              navId={name + '-' + id}
              onRefused={announce}
              onOpen={() => onOpen(item)}
            >
              <button
                data-nav-id={'remove-' + name + '-' + id}
                aria-label={`Remove ${itemName(item)} from ${name}`}
                onClick={() =>
                  void remove(item)
                    .then(() => {
                      announce(`${itemName(item)} removed from ${name}.`);
                      refresh();
                    })
                    .catch(fail)
                }
              >
                Remove
              </button>
            </MediaRow>
          );
        })}
      </ul>
      <Announcer {...notice} />
    </section>
  );
}
