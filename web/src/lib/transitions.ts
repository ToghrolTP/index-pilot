/**
 * Native View Transitions API + top-layer dialog animation helpers for Qwik CSR.
 * Mirrors the architecture of React <ViewTransition> (audit -> persistent chrome
 * isolation -> shared sliding indicators -> morphs -> enter/exit reveals) with
 * graceful degradation and strict prefers-reduced-motion compliance.
 */

interface ViewTransitionLike {
  finished: Promise<void>;
  ready: Promise<void>;
  updateCallbackDone: Promise<void>;
  skipTransition?: () => void;
}

type StartViewTransitionFn = (
  callback: () => void | Promise<void>,
) => ViewTransitionLike;

function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return false;
  }
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

function flushQwikDom(): Promise<void> {
  return Promise.resolve().then(
    () => new Promise<void>((resolve) => setTimeout(resolve, 16)),
  );
}

/**
 * Wrap a Qwik store/DOM update inside `document.startViewTransition` when supported
 * and motion is permitted, flushing Qwik's microtask render queue (without blocking
 * on `requestAnimationFrame`, which browsers pause while a View Transition callback
 * is pending).
 */
export async function runViewTransition(
  update: () => void | Promise<void>,
): Promise<void> {
  if (typeof document === 'undefined' || prefersReducedMotion()) {
    await update();
    return;
  }

  const startVT = (
    document as Document & { startViewTransition?: StartViewTransitionFn }
  ).startViewTransition;

  if (typeof startVT !== 'function') {
    await update();
    return;
  }

  try {
    const transition = startVT.call(document, async () => {
      await update();
      await flushQwikDom();
    });
    transition.ready?.catch?.(() => {});
    transition.finished?.catch?.(() => {});
    await transition.updateCallbackDone?.catch?.(() => {});
  } catch {
    // Fallback if a concurrent transition aborted or browser rejected startViewTransition.
    await update();
  }
}

let cachedDisplayTransitionSupport: boolean | undefined;

/**
 * Reliably detect discrete `display` transition support (Firefox 129+ parses
 * `transition-behavior: allow-discrete` without transitioning `display`).
 */
export function canTransitionDisplay(): boolean {
  if (cachedDisplayTransitionSupport !== undefined) {
    return cachedDisplayTransitionSupport;
  }
  if (
    typeof window === 'undefined' ||
    typeof document === 'undefined' ||
    !window.CSS?.supports?.('transition-behavior', 'allow-discrete') ||
    !document.body
  ) {
    return false;
  }

  const probe = document.createElement('div');
  probe.style.cssText = 'transition: display 1s allow-discrete !important; display: block;';
  document.body.appendChild(probe);
  void getComputedStyle(probe).display;
  probe.style.display = 'none';
  cachedDisplayTransitionSupport = getComputedStyle(probe).display === 'block';
  probe.remove();
  return cachedDisplayTransitionSupport;
}

export function supportsTopLayerExit(): boolean {
  if (typeof window === 'undefined') {
    return false;
  }
  return Boolean(window.CSS?.supports?.('overlay', 'auto') && canTransitionDisplay());
}

/**
 * Close a modal `<dialog>` with smooth exit animation across both Chromium (native
 * `overlay` + `allow-discrete`) and Firefox/Safari (`data-closing` fallback).
 */
export async function closeDialogWithAnimation(
  dialog: HTMLDialogElement | undefined,
): Promise<void> {
  if (!dialog || !dialog.open) {
    return;
  }

  if (!supportsTopLayerExit() && !prefersReducedMotion()) {
    if (dialog.hasAttribute('data-closing')) {
      return;
    }
    dialog.setAttribute('data-closing', '');
    const animations =
      typeof dialog.getAnimations === 'function'
        ? dialog.getAnimations({ subtree: true })
        : [];
    if (animations.length > 0) {
      await Promise.race([
        Promise.allSettled(animations.map((a) => a.finished)),
        new Promise((resolve) => setTimeout(resolve, 400)),
      ]);
    }
    if (!dialog.hasAttribute('data-closing')) {
      return;
    }
    dialog.removeAttribute('data-closing');
  }

  if (dialog.open) {
    dialog.close();
  }
}
