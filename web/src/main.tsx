import '@builder.io/qwik/qwikloader.js';
import { render } from '@builder.io/qwik';
import { App } from './app';
import './styles/tokens.css';
import './styles/workbench.css';

const root = document.getElementById('app');
if (root) {
  void render(root, <App />);
}
