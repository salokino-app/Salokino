import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import { favouriteSet, favouritesList, type ListItem } from '../api/lists';
import { itemName, MediaRow } from './MediaRow';
import { useNotice } from './useNotice';

export function Favourites({ onOpen }: { onOpen: (item: ListItem) => void }) {
  const [items, setItems] = useState<ListItem[]>();
  const { notice, announce, fail } = useNotice();
  const refresh = useCallback(() => {
    favouritesList().then(setItems).catch(fail);
  }, [fail]);
  useEffect(refresh, [refresh]);

  return (
    <section aria-label="Favourites">
      {items?.length === 0 && <p>No favourites yet.</p>}
      <ul className="media-list">
        {items?.map(item => {
          const id = `${item.mediaKind}-${item.mediaId}`;
          return (
            <MediaRow
              key={id}
              item={item}
              navId={'favourite-' + id}
              onOpen={() => onOpen(item)}
            >
              <button
                data-nav-id={'unfavourite-' + id}
                aria-label={`Remove ${itemName(item)} from favourites`}
                onClick={() =>
                  void favouriteSet(item, false)
                    .then(() => {
                      announce(`${itemName(item)} removed from favourites.`);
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
