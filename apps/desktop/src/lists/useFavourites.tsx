import { useCallback, useEffect, useState } from 'react';
import {
  favouriteSet,
  favouritesList,
  sameMedia,
  type MediaRef,
} from '../api/lists';
import { useNotice } from './useNotice';

/** The favourites of the profile, for the buttons of a page. */
export function useFavourites() {
  const [saved, setSaved] = useState<MediaRef[]>([]);
  const { notice, announce, fail } = useNotice();
  useEffect(() => {
    let active = true;
    favouritesList()
      .then(all => active && setSaved(all ?? []))
      .catch(fail);
    return () => {
      active = false;
    };
  }, [fail]);

  const has = (media: MediaRef) => saved.some(s => sameMedia(s, media));
  const toggle = useCallback(
    (media: MediaRef, name: string, favourite: boolean) =>
      void favouriteSet(media, favourite)
        .then(() => {
          setSaved(all =>
            favourite ? [...all, media] : all.filter(s => !sameMedia(s, media)),
          );
          announce(
            `${name} ${favourite ? 'added to' : 'removed from'} favourites.`,
          );
        })
        .catch(fail),
    [announce, fail],
  );
  return { has, toggle, notice, announce, fail };
}

export type Favourites = ReturnType<typeof useFavourites>;
