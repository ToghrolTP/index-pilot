import { component$ } from '@builder.io/qwik';

export type IconName =
  | 'database'
  | 'play'
  | 'lightning'
  | 'file-text'
  | 'arrow-counter-clockwise'
  | 'sparkle'
  | 'copy'
  | 'check'
  | 'sun'
  | 'moon'
  | 'x'
  | 'download-simple'
  | 'caret-down'
  | 'caret-right'
  | 'table'
  | 'code'
  | 'arrows-clockwise'
  | 'warning-circle'
  | 'palette'
  | 'tune'
  | 'terminal'
  | 'speed'
  | 'contrast'
  | 'auto-mode'
  | 'restart';

const MATERIAL_SYMBOLS: Record<IconName, string> = {
  database: 'database',
  play: 'play_arrow',
  lightning: 'bolt',
  'file-text': 'description',
  'arrow-counter-clockwise': 'undo',
  sparkle: 'auto_awesome',
  copy: 'content_copy',
  check: 'check',
  sun: 'light_mode',
  moon: 'dark_mode',
  x: 'close',
  'download-simple': 'download',
  'caret-down': 'expand_more',
  'caret-right': 'chevron_right',
  table: 'table_chart',
  code: 'code',
  'arrows-clockwise': 'refresh',
  'warning-circle': 'warning',
  palette: 'palette',
  tune: 'tune',
  terminal: 'terminal',
  speed: 'speed',
  contrast: 'contrast',
  'auto-mode': 'brightness_auto',
  restart: 'restart_alt',
};

export interface IconProps {
  name: IconName;
  slot?: string;
  filled?: boolean;
  class?: string;
}

export const Icon = component$<IconProps>(({ name, slot, filled, class: className }) => {
  const glyph = MATERIAL_SYMBOLS[name];
  const classes = ['m3-symbol', filled ? 'is-filled' : '', className ?? '']
    .filter(Boolean)
    .join(' ');

  return (
    <md-icon slot={slot} class={classes} aria-hidden="true">
      {glyph}
    </md-icon>
  );
});
