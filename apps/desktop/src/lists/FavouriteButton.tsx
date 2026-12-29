import type { MediaRef } from '../api/lists';
import type { Favourites } from './useFavourites';

export function FavouriteButton({
  favourites,
  media,
  name,
}: {
  favourites: Favourites;
  media: MediaRef;
  name: string;
}) {
  const saved = favourites.has(media);
  return (
    <button
      data-nav-id={`favourite-${media.mediaKind}-${media.mediaId}`}
      aria-label={`${saved ? 'Remove' : 'Add'} ${name} ${saved ? 'from' : 'to'} favourites`}
      onClick={() => favourites.toggle(media, name, !saved)}
    >
      {saved ? 'Remove from favourites' : 'Add to favourites'}
    </button>
  );
}
