import { component$, useSignal, useVisibleTask$, type PropFunction } from '@builder.io/qwik';
import type { MdDialog } from '@material/web/dialog/dialog.js';
import type { UiMessages } from '../lib/i18n';
import {
  M3_SEED_PRESETS,
  type M3ColorMode,
  type M3ContrastLevel,
  type M3SchemeVariant,
  type M3ThemeConfig,
} from '../lib/m3-theme';
import { Icon } from './Icon';

export interface ThemeDialogProps {
  t: UiMessages;
  open: boolean;
  config: M3ThemeConfig;
  onUpdateConfig$: PropFunction<(patch: Partial<M3ThemeConfig>) => void>;
  onReset$: PropFunction<() => void>;
  onClose$: PropFunction<() => void>;
}

const SEED_LABEL_KEYS: Record<string, keyof UiMessages> = {
  cobalt: 'seedCobalt',
  indigo: 'seedIndigo',
  teal: 'seedTeal',
  emerald: 'seedEmerald',
  terracotta: 'seedTerracotta',
  ochre: 'seedOchre',
};

export const ThemeDialog = component$<ThemeDialogProps>((props) => {
  const { t, config, onUpdateConfig$, onReset$, onClose$ } = props;
  const dialogRef = useSignal<MdDialog>();

  useVisibleTask$(({ track }) => {
    const isOpen = track(() => props.open);
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen && !dialog.open) {
      dialog.open = true;
    } else if (!isOpen && dialog.open) {
      dialog.open = false;
    }
  });

  const modes: { id: M3ColorMode; label: string }[] = [
    { id: 'system', label: t.themeModeSystem },
    { id: 'light', label: t.themeModeLight },
    { id: 'dark', label: t.themeModeDark },
  ];

  const variants: { id: M3SchemeVariant; label: string }[] = [
    { id: 'tonalSpot', label: t.themeVariantTonalSpot },
    { id: 'expressive', label: t.themeVariantExpressive },
    { id: 'vibrant', label: t.themeVariantVibrant },
    { id: 'fidelity', label: t.themeVariantFidelity },
    { id: 'neutral', label: t.themeVariantNeutral },
    { id: 'monochrome', label: t.themeVariantMonochrome },
  ];

  const contrasts: { id: M3ContrastLevel; label: string }[] = [
    { id: 'standard', label: t.themeContrastStandard },
    { id: 'medium', label: t.themeContrastMedium },
    { id: 'high', label: t.themeContrastHigh },
  ];

  return (
    <md-dialog
      ref={dialogRef}
      class="m3-theme-dialog"
      aria-labelledby="m3-theme-dialog-title"
      onClosed$={() => {
        if (props.open) {
          void onClose$();
        }
      }}
    >
      <Icon name="palette" slot="icon" filled />

      <div slot="headline" id="m3-theme-dialog-title" class="m3-dialog-headline-stack">
        <span>{t.themeStudioTitle}</span>
        <span class="md-typescale-body-small m3-dialog-subtitle">{t.themeStudioSubtitle}</span>
      </div>

      <div slot="content" class="m3-theme-studio-body">
        {/* 1. HCT Seed Color Swatches + Custom Color Picker */}
        <section class="m3-studio-section">
          <h3 class="md-typescale-title-small m3-studio-heading">{t.themeSeedLabel}</h3>
          <div class="m3-seed-grid">
            {M3_SEED_PRESETS.map((preset) => {
              const selected = config.seed.toUpperCase() === preset.hex.toUpperCase();
              const labelKey = SEED_LABEL_KEYS[preset.id];
              const label = labelKey ? t[labelKey] : preset.id;
              return (
                <button
                  key={preset.id}
                  type="button"
                  class={`m3-seed-swatch ${selected ? 'is-selected' : ''}`}
                  aria-label={`${label} (${preset.hex})`}
                  aria-pressed={selected}
                  title={`${label} (${preset.hex})`}
                  onClick$={() => onUpdateConfig$({ seed: preset.hex })}
                >
                  <md-ripple />
                  <md-focus-ring />
                  <span class="m3-seed-circle" style={`background: ${preset.hex};`}>
                    {selected && <Icon name="check" class="m3-seed-check" />}
                  </span>
                  <span class="md-typescale-label-small">{label}</span>
                </button>
              );
            })}

            <label class="m3-seed-swatch m3-seed-custom" title={t.themeCustomColorLabel}>
              <input
                type="color"
                class="m3-seed-color-input"
                aria-label={t.themeCustomColorLabel}
                value={config.seed}
                onInput$={(_, el) => onUpdateConfig$({ seed: el.value.toUpperCase() })}
              />
              <span class="m3-seed-circle m3-seed-custom-circle" style={`background: ${config.seed};`}>
                <Icon name="tune" class="m3-seed-check" />
              </span>
              <span class="md-typescale-label-small mono ltr-isolate">{config.seed}</span>
            </label>
          </div>
        </section>

        <md-divider />

        {/* 2. Color Polarity (System / Light / Dark) */}
        <section class="m3-studio-section">
          <h3 class="md-typescale-title-small m3-studio-heading">{t.themeModeLabel}</h3>
          <md-chip-set>
            {modes.map((m) => {
              const selected = config.mode === m.id;
              return (
                <md-filter-chip
                  key={m.id}
                  label={m.label}
                  selected={selected}
                  onClick$={(_, el) => {
                    el.selected = true;
                    void onUpdateConfig$({ mode: m.id });
                  }}
                />
              );
            })}
          </md-chip-set>
        </section>

        {/* 3. Dynamic Scheme Variant */}
        <section class="m3-studio-section">
          <h3 class="md-typescale-title-small m3-studio-heading">{t.themeVariantLabel}</h3>
          <md-chip-set>
            {variants.map((v) => {
              const selected = config.variant === v.id;
              return (
                <md-filter-chip
                  key={v.id}
                  label={v.label}
                  selected={selected}
                  onClick$={(_, el) => {
                    el.selected = true;
                    void onUpdateConfig$({ variant: v.id });
                  }}
                />
              );
            })}
          </md-chip-set>
        </section>

        {/* 4. Contrast Level (Standard / Medium / High AAA) */}
        <section class="m3-studio-section">
          <h3 class="md-typescale-title-small m3-studio-heading">{t.themeContrastLabel}</h3>
          <md-chip-set>
            {contrasts.map((c) => {
              const selected = config.contrast === c.id;
              return (
                <md-filter-chip
                  key={c.id}
                  label={c.label}
                  selected={selected}
                  onClick$={(_, el) => {
                    el.selected = true;
                    void onUpdateConfig$({ contrast: c.id });
                  }}
                />
              );
            })}
          </md-chip-set>
        </section>

        <md-divider />

        {/* 5. Live M3 Tonal Role Preview */}
        <section class="m3-studio-section">
          <h3 class="md-typescale-title-small m3-studio-heading">{t.themePreviewLabel}</h3>
          <div class="m3-role-preview-grid">
            <span class="m3-role-tile is-primary md-typescale-label-small">
              {t.themeRolePrimary}
            </span>
            <span class="m3-role-tile is-secondary md-typescale-label-small">
              {t.themeRoleSecondary}
            </span>
            <span class="m3-role-tile is-tertiary md-typescale-label-small">
              {t.themeRoleTertiary}
            </span>
            <span class="m3-role-tile is-surface md-typescale-label-small">
              {t.themeRoleSurface}
            </span>
            <span class="m3-role-tile is-success md-typescale-label-small">
              {t.themeRoleSuccess}
            </span>
            <span class="m3-role-tile is-error md-typescale-label-small">
              {t.themeRoleError}
            </span>
          </div>
        </section>
      </div>

      <div slot="actions" class="m3-dialog-actions-spread">
        <md-text-button onClick$={() => onReset$()}>
          <Icon name="restart" slot="icon" />
          {t.themeResetBtn}
        </md-text-button>

        <md-filled-button autofocus onClick$={() => onClose$()}>
          {t.closeBtn}
        </md-filled-button>
      </div>
    </md-dialog>
  );
});
