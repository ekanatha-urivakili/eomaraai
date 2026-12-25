import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './styles.css';
import { registerWorker } from './pwa';
import { App } from './shell/App';
import { listenForKeys } from './shell/keys';
import { trackKeyboard } from './shell/viewport';
import { startAlerts } from './state/alerts';
import { sharedToken, start } from './state/app';

trackKeyboard();
startAlerts();
listenForKeys();
createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>);
if (!sharedToken()) void start(); // a shared chat needs no account
registerWorker();
