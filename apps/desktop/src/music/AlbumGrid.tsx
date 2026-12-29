import { Cover } from './Cover';
import type { Album } from './groups';

export function AlbumGrid({
  albums,
  onOpen,
}: {
  albums: Album[];
  onOpen: (album: Album) => void;
}) {
  return (
    <div className="poster-grid">
      {albums.map(album => (
        <button
          className="poster-tile"
          key={album.id}
          data-nav-id={'album-' + album.id}
          onClick={() => onOpen(album)}
        >
          <Cover imageKey={album.coverKey} name={album.title} />
          <strong>{album.title}</strong>
          <span className="poster-tile__status">
            {[album.artist, album.year, album.explicit && 'Explicit']
              .filter(Boolean)
              .join(' · ')}
          </span>
        </button>
      ))}
    </div>
  );
}
