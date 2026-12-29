import { useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import type { BrowseItem } from '../api/browse';
import {
  favouriteSet,
  favouritesList,
  fileRef,
  sameMedia,
  titleRef,
} from '../api/lists';
import { AddToPlaylist } from './AddToPlaylist';
import { useNotice } from './useNotice';

/**
 * The list buttons of a detail page. `target` is the film or the episode that
 * "Add to a playlist" takes.
 */
export function ItemActions({
  item,
  target,
}: {
  item: BrowseItem;
  target: BrowseItem;
}) {
  const [favourite, setFavourite] = useState(false);
  const [adding, setAdding] = useState(false);
  const { notice, announce, fail } = useNotice();
  const { mediaKind, mediaId } = titleRef(item);
  const name = item.series || item.title;

  useEffect(() => {
    let active = true;
    favouritesList()
      .then(all => {
        if (active)
          setFavourite(all.some(f => sameMedia(f, { mediaKind, mediaId })));
      })
      .catch(fail);
    return () => {
      active = false;
    };
  }, [mediaKind, mediaId, fail]);

  const toggle = () =>
    favouriteSet({ mediaKind, mediaId }, !favourite)
      .then(() => {
        setFavourite(!favourite);
        announce(
          `${name} ${favourite ? 'removed from' : 'added to'} favourites.`,
        );
      })
      .catch(fail);

  return (
    <>
      <button data-nav-id="favourite" onClick={() => void toggle()}>
        {favourite ? 'Remove from favourites' : 'Add to favourites'}
      </button>
      <button data-nav-id="add-to-playlist" onClick={() => setAdding(true)}>
        {item.seriesId
          ? `Add episode ${target.episode} to a playlist`
          : 'Add to a playlist'}
      </button>
      {adding && (
        <AddToPlaylist
          media={fileRef(target)}
          title={target.title}
          onClose={() => setAdding(false)}
          onAdded={announce}
          onFail={fail}
        />
      )}
      <Announcer {...notice} />
    </>
  );
}
