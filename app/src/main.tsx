import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App.tsx';
import { fontsReady } from './fonts.ts';
import './theme.css';

const root = createRoot(document.getElementById('root')!);
// The letters first, then the window: a font that came later would move every line (specs/151 §15.2 item 2).
void fontsReady(document.fonts).then(() => root.render(<StrictMode><App /></StrictMode>));
