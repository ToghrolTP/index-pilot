import {
  Blend,
  DynamicScheme,
  Hct,
  MaterialDynamicColors,
  SchemeExpressive,
  SchemeFidelity,
  SchemeMonochrome,
  SchemeNeutral,
  SchemeTonalSpot,
  SchemeVibrant,
  TonalPalette,
  argbFromHex,
  hexFromArgb,
} from '@material/material-color-utilities';

export type M3ColorMode = 'system' | 'light' | 'dark';

export type M3SchemeVariant =
  | 'tonalSpot'
  | 'expressive'
  | 'vibrant'
  | 'fidelity'
  | 'neutral'
  | 'monochrome';

export type M3ContrastLevel = 'standard' | 'medium' | 'high';

export interface M3ThemeConfig {
  seed: string;
  mode: M3ColorMode;
  variant: M3SchemeVariant;
  contrast: M3ContrastLevel;
}

export interface M3SeedPreset {
  id: string;
  hex: string;
}

export const M3_SEED_PRESETS: readonly M3SeedPreset[] = [
  { id: 'cobalt', hex: '#1B6EF3' },
  { id: 'indigo', hex: '#4F46E5' },
  { id: 'teal', hex: '#006A6A' },
  { id: 'emerald', hex: '#2E6B3E' },
  { id: 'terracotta', hex: '#A63A2B' },
  { id: 'ochre', hex: '#8A5600' },
] as const;

export const DEFAULT_M3_THEME: M3ThemeConfig = {
  seed: '#1B6EF3',
  mode: 'system',
  variant: 'tonalSpot',
  contrast: 'standard',
};

export const M3_THEME_STORAGE_KEY = 'index-pilot-m3-theme';
export const LEGACY_SCHEME_STORAGE_KEY = 'color-scheme';

const CONTRAST_VALUES: Record<M3ContrastLevel, number> = {
  standard: 0.0,
  medium: 0.5,
  high: 1.0,
};

const HEX_PATTERN = /^#[0-9a-fA-F]{6}$/;

const VALID_MODES = new Set<M3ColorMode>(['system', 'light', 'dark']);
const VALID_VARIANTS = new Set<M3SchemeVariant>([
  'tonalSpot',
  'expressive',
  'vibrant',
  'fidelity',
  'neutral',
  'monochrome',
]);
const VALID_CONTRASTS = new Set<M3ContrastLevel>(['standard', 'medium', 'high']);

const mdc = new MaterialDynamicColors();

/**
 * Exact 50 `--md-sys-color-*` token mappings matching `@material/web/tokens/_md-sys-color.scss`.
 */
const M3_SYS_COLOR_ACCESSORS = [
  ['background', () => mdc.background()],
  ['error', () => mdc.error()],
  ['error-container', () => mdc.errorContainer()],
  ['inverse-on-surface', () => mdc.inverseOnSurface()],
  ['inverse-primary', () => mdc.inversePrimary()],
  ['inverse-surface', () => mdc.inverseSurface()],
  ['on-background', () => mdc.onBackground()],
  ['on-error', () => mdc.onError()],
  ['on-error-container', () => mdc.onErrorContainer()],
  ['on-primary', () => mdc.onPrimary()],
  ['on-primary-container', () => mdc.onPrimaryContainer()],
  ['on-primary-fixed', () => mdc.onPrimaryFixed()],
  ['on-primary-fixed-variant', () => mdc.onPrimaryFixedVariant()],
  ['on-secondary', () => mdc.onSecondary()],
  ['on-secondary-container', () => mdc.onSecondaryContainer()],
  ['on-secondary-fixed', () => mdc.onSecondaryFixed()],
  ['on-secondary-fixed-variant', () => mdc.onSecondaryFixedVariant()],
  ['on-surface', () => mdc.onSurface()],
  ['on-surface-variant', () => mdc.onSurfaceVariant()],
  ['on-tertiary', () => mdc.onTertiary()],
  ['on-tertiary-container', () => mdc.onTertiaryContainer()],
  ['on-tertiary-fixed', () => mdc.onTertiaryFixed()],
  ['on-tertiary-fixed-variant', () => mdc.onTertiaryFixedVariant()],
  ['outline', () => mdc.outline()],
  ['outline-variant', () => mdc.outlineVariant()],
  ['primary', () => mdc.primary()],
  ['primary-container', () => mdc.primaryContainer()],
  ['primary-fixed', () => mdc.primaryFixed()],
  ['primary-fixed-dim', () => mdc.primaryFixedDim()],
  ['scrim', () => mdc.scrim()],
  ['secondary', () => mdc.secondary()],
  ['secondary-container', () => mdc.secondaryContainer()],
  ['secondary-fixed', () => mdc.secondaryFixed()],
  ['secondary-fixed-dim', () => mdc.secondaryFixedDim()],
  ['shadow', () => mdc.shadow()],
  ['surface', () => mdc.surface()],
  ['surface-bright', () => mdc.surfaceBright()],
  ['surface-container', () => mdc.surfaceContainer()],
  ['surface-container-high', () => mdc.surfaceContainerHigh()],
  ['surface-container-highest', () => mdc.surfaceContainerHighest()],
  ['surface-container-low', () => mdc.surfaceContainerLow()],
  ['surface-container-lowest', () => mdc.surfaceContainerLowest()],
  ['surface-dim', () => mdc.surfaceDim()],
  ['surface-tint', () => mdc.surfaceTint()],
  ['surface-variant', () => mdc.surfaceVariant()],
  ['tertiary', () => mdc.tertiary()],
  ['tertiary-container', () => mdc.tertiaryContainer()],
  ['tertiary-fixed', () => mdc.tertiaryFixed()],
  ['tertiary-fixed-dim', () => mdc.tertiaryFixedDim()],
] as const;

export function normalizeSeedHex(hex: string): string {
  const trimmed = hex.trim();
  if (HEX_PATTERN.test(trimmed)) {
    return trimmed.toUpperCase();
  }
  return DEFAULT_M3_THEME.seed;
}

export function contrastToNumber(contrast: M3ContrastLevel): number {
  return CONTRAST_VALUES[contrast] ?? 0.0;
}

export function createDynamicScheme(
  seedHex: string,
  isDark: boolean,
  variant: M3SchemeVariant,
  contrast: M3ContrastLevel,
): DynamicScheme {
  const sourceHct = Hct.fromInt(argbFromHex(normalizeSeedHex(seedHex)));
  const contrastLevel = contrastToNumber(contrast);

  switch (variant) {
    case 'expressive':
      return new SchemeExpressive(sourceHct, isDark, contrastLevel);
    case 'vibrant':
      return new SchemeVibrant(sourceHct, isDark, contrastLevel);
    case 'fidelity':
      return new SchemeFidelity(sourceHct, isDark, contrastLevel);
    case 'neutral':
      return new SchemeNeutral(sourceHct, isDark, contrastLevel);
    case 'monochrome':
      return new SchemeMonochrome(sourceHct, isDark, contrastLevel);
    case 'tonalSpot':
    default:
      return new SchemeTonalSpot(sourceHct, isDark, contrastLevel);
  }
}

interface HarmonizedRoleTones {
  color: number;
  onColor: number;
  container: number;
  onContainer: number;
}

function getHarmonizedTones(
  isDark: boolean,
  contrast: M3ContrastLevel,
): HarmonizedRoleTones {
  if (isDark) {
    if (contrast === 'high') {
      return { color: 92, onColor: 8, container: 24, onContainer: 98 };
    }
    if (contrast === 'medium') {
      return { color: 86, onColor: 14, container: 28, onContainer: 94 };
    }
    return { color: 80, onColor: 20, container: 30, onContainer: 90 };
  }

  if (contrast === 'high') {
    return { color: 22, onColor: 100, container: 86, onContainer: 6 };
  }
  if (contrast === 'medium') {
    return { color: 32, onColor: 100, container: 88, onContainer: 8 };
  }
  return { color: 40, onColor: 100, container: 90, onContainer: 10 };
}

function computeHarmonizedCustomRole(
  roleName: string,
  baseHex: string,
  seedArgb: number,
  isDark: boolean,
  variant: M3SchemeVariant,
  contrast: M3ContrastLevel,
): Record<string, string> {
  const baseArgb = argbFromHex(baseHex);
  const harmonizedArgb = Blend.harmonize(baseArgb, seedArgb);
  const hct = Hct.fromInt(harmonizedArgb);
  const palette =
    variant === 'monochrome'
      ? TonalPalette.fromHueAndChroma(hct.hue, 0)
      : TonalPalette.fromHueAndChroma(
          hct.hue,
          variant === 'neutral' ? Math.min(hct.chroma, 22) : Math.max(hct.chroma, 38),
        );
  const tones = getHarmonizedTones(isDark, contrast);

  return {
    [`--md-custom-color-${roleName}`]: hexFromArgb(palette.tone(tones.color)),
    [`--md-custom-color-on-${roleName}`]: hexFromArgb(palette.tone(tones.onColor)),
    [`--md-custom-color-${roleName}-container`]: hexFromArgb(palette.tone(tones.container)),
    [`--md-custom-color-on-${roleName}-container`]: hexFromArgb(palette.tone(tones.onContainer)),
  };
}

/**
 * Generates all 49 official `--md-sys-color-*` properties plus M3 harmonized custom
 * semantic roles (`success`, `warning`) for the requested HCT seed, scheme variant,
 * polarity, and contrast level.
 */
export function generateM3ColorTokens(
  config: Pick<M3ThemeConfig, 'seed' | 'variant' | 'contrast'>,
  isDark: boolean,
): Record<string, string> {
  const seed = normalizeSeedHex(config.seed);
  const scheme = createDynamicScheme(seed, isDark, config.variant, config.contrast);
  const tokens: Record<string, string> = {};

  for (const [tokenName, getColor] of M3_SYS_COLOR_ACCESSORS) {
    tokens[`--md-sys-color-${tokenName}`] = hexFromArgb(getColor().getArgb(scheme));
  }

  const seedArgb = argbFromHex(seed);
  Object.assign(
    tokens,
    computeHarmonizedCustomRole(
      'success',
      '#1E8E3E',
      seedArgb,
      isDark,
      config.variant,
      config.contrast,
    ),
    computeHarmonizedCustomRole(
      'warning',
      '#B56B00',
      seedArgb,
      isDark,
      config.variant,
      config.contrast,
    ),
  );

  return tokens;
}

export function resolveSystemDark(): boolean {
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }
  return false;
}

export function resolveIsDark(mode: M3ColorMode): boolean {
  if (mode === 'dark') {
    return true;
  }
  if (mode === 'light') {
    return false;
  }
  return resolveSystemDark();
}

export function sanitizeM3ThemeConfig(raw: unknown): M3ThemeConfig {
  if (!raw || typeof raw !== 'object') {
    return { ...DEFAULT_M3_THEME };
  }
  const obj = raw as Record<string, unknown>;
  const seed = typeof obj.seed === 'string' ? normalizeSeedHex(obj.seed) : DEFAULT_M3_THEME.seed;
  const mode =
    typeof obj.mode === 'string' && VALID_MODES.has(obj.mode as M3ColorMode)
      ? (obj.mode as M3ColorMode)
      : DEFAULT_M3_THEME.mode;
  const variant =
    typeof obj.variant === 'string' && VALID_VARIANTS.has(obj.variant as M3SchemeVariant)
      ? (obj.variant as M3SchemeVariant)
      : DEFAULT_M3_THEME.variant;
  const contrast =
    typeof obj.contrast === 'string' && VALID_CONTRASTS.has(obj.contrast as M3ContrastLevel)
      ? (obj.contrast as M3ContrastLevel)
      : DEFAULT_M3_THEME.contrast;

  return { seed, mode, variant, contrast };
}

export function loadStoredM3Theme(): M3ThemeConfig {
  if (typeof window === 'undefined') {
    return { ...DEFAULT_M3_THEME };
  }
  try {
    const raw = window.localStorage.getItem(M3_THEME_STORAGE_KEY);
    if (raw) {
      return sanitizeM3ThemeConfig(JSON.parse(raw));
    }
    const legacy = window.localStorage.getItem(LEGACY_SCHEME_STORAGE_KEY);
    if (legacy === 'light' || legacy === 'dark') {
      return { ...DEFAULT_M3_THEME, mode: legacy };
    }
  } catch {
    // Ignore storage errors in restricted browser contexts.
  }
  return { ...DEFAULT_M3_THEME };
}

export function saveM3Theme(config: M3ThemeConfig): void {
  if (typeof window === 'undefined') {
    return;
  }
  try {
    window.localStorage.setItem(M3_THEME_STORAGE_KEY, JSON.stringify(config));
    if (config.mode === 'light' || config.mode === 'dark') {
      window.localStorage.setItem(LEGACY_SCHEME_STORAGE_KEY, config.mode);
    } else {
      window.localStorage.removeItem(LEGACY_SCHEME_STORAGE_KEY);
    }
  } catch {
    // Ignore storage errors in restricted browser contexts.
  }
}

export function applyM3ThemeToDocument(config: M3ThemeConfig): boolean {
  const isDark = resolveIsDark(config.mode);
  if (typeof document === 'undefined') {
    return isDark;
  }

  const tokens = generateM3ColorTokens(config, isDark);
  const root = document.documentElement;
  for (const [prop, val] of Object.entries(tokens)) {
    root.style.setProperty(prop, val);
  }

  root.dataset.m3Scheme = isDark ? 'dark' : 'light';
  root.dataset.m3Variant = config.variant;
  root.dataset.m3Contrast = config.contrast;

  const meta = document.querySelector('meta[name="color-scheme"]');
  if (meta) {
    meta.setAttribute('content', config.mode === 'system' ? 'light dark' : config.mode);
  }

  return isDark;
}
