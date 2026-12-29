import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { onRemoteKeys } from './nav/remoteKeys';
import { Root } from './Root';
import './styles.css';

void onRemoteKeys().catch(console.error);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
