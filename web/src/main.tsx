import '@builder.io/qwik/qwikloader.js';
import qwikLoader from '@builder.io/qwik/qwikloader.js?raw';
import { render } from '@builder.io/qwik';
import { App } from './app';
import './ring-ui/tokens.css';
import './ring-ui/styles.css';
import './styles.css';

// @builder.io/qwik sets sideEffects: false, so Rollup drops the bare qwikloader import in prod builds.
if (!document.getElementById('qwikloader')) {
  const script = document.createElement('script');
  script.id = 'qwikloader';
  script.textContent = qwikLoader;
  document.head.appendChild(script);
}

const root = document.getElementById('app');
if (root) {
  void render(root, <App />);
}
