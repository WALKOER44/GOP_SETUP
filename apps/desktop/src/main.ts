import { mount } from 'svelte';

import App from './App.svelte';
import './app.css';

const THEME_KEY = 'gop.theme';

function resolveInitialTheme(): boolean {
  try {
    const stored = localStorage.getItem(THEME_KEY);
    if (stored === 'dark') return true;
    if (stored === 'light') return false;
  } catch {
    // Storage can be unavailable in locked-down environments; fall back to OS preference.
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

document.documentElement.classList.toggle('dark', resolveInitialTheme());

const target = document.getElementById('app');

if (!target) {
  throw new Error('GOP: mount point #app is missing from index.html');
}

mount(App, { target });
