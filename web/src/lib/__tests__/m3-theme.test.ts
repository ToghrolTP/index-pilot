import { Contrast, Hct, argbFromHex } from '@material/material-color-utilities';
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_M3_THEME,
  M3_SEED_PRESETS,
  generateM3ColorTokens,
  normalizeSeedHex,
  sanitizeM3ThemeConfig,
  type M3SchemeVariant,
} from '../m3-theme';

function contrastRatioHex(hexA: string, hexB: string): number {
  const toneA = Hct.fromInt(argbFromHex(hexA)).tone;
  const toneB = Hct.fromInt(argbFromHex(hexB)).tone;
  return Contrast.ratioOfTones(toneA, toneB);
}

describe('Material 3 HCT Dynamic Color Engine', () => {
  it('generates all 49 official --md-sys-color-* tokens plus harmonized custom roles', () => {
    const lightTokens = generateM3ColorTokens(DEFAULT_M3_THEME, false);
    const darkTokens = generateM3ColorTokens(DEFAULT_M3_THEME, true);

    const sysKeys = Object.keys(lightTokens).filter((k) => k.startsWith('--md-sys-color-'));
    expect(sysKeys.length).toBe(49);

    const requiredRoles = [
      '--md-sys-color-primary',
      '--md-sys-color-on-primary',
      '--md-sys-color-primary-container',
      '--md-sys-color-on-primary-container',
      '--md-sys-color-secondary',
      '--md-sys-color-secondary-container',
      '--md-sys-color-tertiary',
      '--md-sys-color-error',
      '--md-sys-color-surface',
      '--md-sys-color-surface-dim',
      '--md-sys-color-surface-bright',
      '--md-sys-color-surface-container-lowest',
      '--md-sys-color-surface-container-low',
      '--md-sys-color-surface-container',
      '--md-sys-color-surface-container-high',
      '--md-sys-color-surface-container-highest',
      '--md-sys-color-on-surface',
      '--md-sys-color-on-surface-variant',
      '--md-sys-color-outline',
      '--md-sys-color-outline-variant',
      '--md-sys-color-inverse-surface',
      '--md-sys-color-inverse-on-surface',
      '--md-sys-color-inverse-primary',
      '--md-custom-color-success',
      '--md-custom-color-success-container',
      '--md-custom-color-warning',
      '--md-custom-color-warning-container',
    ];

    for (const role of requiredRoles) {
      expect(lightTokens[role], `light ${role}`).toMatch(/^#[0-9a-f]{6}$/i);
      expect(darkTokens[role], `dark ${role}`).toMatch(/^#[0-9a-f]{6}$/i);
    }

    // Light vs Dark surface polarity must clearly invert.
    const lightSurfaceTone = Hct.fromInt(argbFromHex(lightTokens['--md-sys-color-surface'])).tone;
    const darkSurfaceTone = Hct.fromInt(argbFromHex(darkTokens['--md-sys-color-surface'])).tone;
    expect(lightSurfaceTone).toBeGreaterThan(90);
    expect(darkSurfaceTone).toBeLessThan(15);
  });

  it('increases foreground/background contrast ratios at Medium and High contrast levels', () => {
    const standard = generateM3ColorTokens(
      { seed: '#1B6EF3', variant: 'tonalSpot', contrast: 'standard' },
      false,
    );
    const high = generateM3ColorTokens(
      { seed: '#1B6EF3', variant: 'tonalSpot', contrast: 'high' },
      false,
    );

    const stdPrimaryOnSurface = contrastRatioHex(
      standard['--md-sys-color-primary'],
      standard['--md-sys-color-surface'],
    );
    const highPrimaryOnSurface = contrastRatioHex(
      high['--md-sys-color-primary'],
      high['--md-sys-color-surface'],
    );
    expect(highPrimaryOnSurface).toBeGreaterThan(stdPrimaryOnSurface);
    expect(highPrimaryOnSurface).toBeGreaterThanOrEqual(7);

    const highBodyContrast = contrastRatioHex(
      high['--md-sys-color-on-surface'],
      high['--md-sys-color-surface'],
    );
    expect(highBodyContrast).toBeGreaterThanOrEqual(10);
  });

  it('supports all 6 M3 Dynamic Scheme variants and curated seed presets', () => {
    const variants: M3SchemeVariant[] = [
      'tonalSpot',
      'expressive',
      'vibrant',
      'fidelity',
      'neutral',
      'monochrome',
    ];
    for (const variant of variants) {
      const tokens = generateM3ColorTokens(
        { seed: '#1B6EF3', variant, contrast: 'standard' },
        true,
      );
      expect(tokens['--md-sys-color-primary']).toMatch(/^#[0-9a-f]{6}$/i);
    }

    // Monochrome should produce zero-chroma primary and harmonized success.
    const mono = generateM3ColorTokens(
      { seed: '#1B6EF3', variant: 'monochrome', contrast: 'standard' },
      false,
    );
    expect(Hct.fromInt(argbFromHex(mono['--md-sys-color-primary'])).chroma).toBeLessThan(2);
    expect(Hct.fromInt(argbFromHex(mono['--md-custom-color-success'])).chroma).toBeLessThan(2);

    // Every curated preset produces a distinct primary color.
    const primaries = new Set(
      M3_SEED_PRESETS.map(
        (p) =>
          generateM3ColorTokens({ seed: p.hex, variant: 'tonalSpot', contrast: 'standard' }, false)[
            '--md-sys-color-primary'
          ],
      ),
    );
    expect(primaries.size).toBe(M3_SEED_PRESETS.length);
  });

  it('sanitizes invalid stored configs and seed strings safely', () => {
    expect(normalizeSeedHex('not-a-hex')).toBe(DEFAULT_M3_THEME.seed);
    expect(normalizeSeedHex('#2e6b3e')).toBe('#2E6B3E');
    expect(sanitizeM3ThemeConfig(null)).toEqual(DEFAULT_M3_THEME);
    expect(
      sanitizeM3ThemeConfig({
        seed: '#006a6a',
        mode: 'invalid',
        variant: 'expressive',
        contrast: 'high',
      }),
    ).toEqual({
      seed: '#006A6A',
      mode: 'system',
      variant: 'expressive',
      contrast: 'high',
    });
  });
});
