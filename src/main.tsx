import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import { ExternalOverlayWindow } from './views/ExternalOverlayWindow';
import './index.css';

const isOverlayWindow =
  typeof window !== 'undefined' &&
  new URLSearchParams(window.location.search).get('window') === 'overlay';

createRoot(document.getElementById('root')!).render(
  <StrictMode>{isOverlayWindow ? <ExternalOverlayWindow /> : <App />}</StrictMode>
);
