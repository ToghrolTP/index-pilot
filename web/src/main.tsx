import '@builder.io/qwik/qwikloader.js';
import '@material/web/typography/md-typescale-styles.css';
import './lib/material-web';
import { render } from '@builder.io/qwik';
import { App } from './app';
import { applyM3ThemeToDocument, loadStoredM3Theme } from './lib/m3-theme';
import './styles/tokens.css';
import './styles/workbench.css';

// Synchronously apply persisted Material 3 HCT color tokens before first paint.
applyM3ThemeToDocument(loadStoredM3Theme());

const root = document.getElementById('app');
if (root) {
  void render(root, <App />);
}
