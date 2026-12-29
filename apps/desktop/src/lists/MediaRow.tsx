import type { ReactNode } from 'react';
import type { ListItem } from '../api/lists';

const STATUS = {
  available: '',
  unavailable: 'Source unavailable',
  missing: 'No longer in the library',
  restricted: 'Not available on this profile',
};

export const itemName = (item: ListItem) =>
  item.title ??
  (item.status === 'restricted' ? 'Restricted title' : 'Missing title');

/** One entry of a list: opening it, its state, and the actions on it. */
export function MediaRow({
  item,
  navId,
  onOpen,
  children,
}: {
  item: ListItem;
  navId: string;
  onOpen: () => void;
  children: ReactNode;
}) {
  return (
    <li>
      <button
        data-nav-id={navId}
        disabled={item.status !== 'available'}
        onClick={onOpen}
      >
        {itemName(item)}
      </button>
      {item.status !== 'available' && <span>{STATUS[item.status]}</span>}
      {children}
    </li>
  );
}
