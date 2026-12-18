import { component$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import { Icon, type IconName } from './Icon';

export type NavDestination = 'workbench' | 'presets' | 'schema';

export interface NavigationShellProps {
  t: UiMessages;
  activeDestination: NavDestination;
  presetCount: number;
  tableCount: number;
  canAnalyze: boolean;
  isBusy: boolean;
  onNavigate$: PropFunction<(dest: NavDestination) => void>;
  onAnalyze$: PropFunction<() => void>;
  onOpenThemeStudio$: PropFunction<() => void>;
}

interface NavItemDef {
  id: NavDestination;
  label: string;
  icon: IconName;
  badge?: number;
}

export const NavigationShell = component$<NavigationShellProps>((props) => {
  const items: NavItemDef[] = [
    { id: 'workbench', label: props.t.navWorkbench, icon: 'terminal' },
    { id: 'presets', label: props.t.navPresets, icon: 'code', badge: props.presetCount },
    { id: 'schema', label: props.t.navSchema, icon: 'table', badge: props.tableCount },
  ];

  return (
    <>
      {/* Medium / Expanded / Large / XL: Material 3 Navigation Rail */}
      <nav class="m3-nav-rail" aria-label={props.t.navAriaLabel}>
        <div class="m3-nav-rail-fab">
          <md-fab
            variant="primary"
            size="medium"
            aria-label={props.t.analyzeBtn}
            title={`${props.t.analyzeBtn} (${props.t.shortcutAnalyze})`}
            disabled={props.isBusy || !props.canAnalyze}
            onClick$={() => props.onAnalyze$()}
          >
            <Icon name="play" slot="icon" filled />
          </md-fab>
        </div>

        <div class="m3-nav-rail-destinations">
          {items.map((item) => {
            const active = props.activeDestination === item.id;
            return (
              <button
                key={item.id}
                type="button"
                class={`m3-nav-destination ${active ? 'is-active' : ''}`}
                aria-current={active ? 'page' : undefined}
                onClick$={() => props.onNavigate$(item.id)}
              >
                <span class="m3-nav-indicator">
                  <md-ripple />
                  <md-focus-ring />
                  <Icon name={item.icon} filled={active} />
                  {item.badge !== undefined && item.badge > 0 && (
                    <md-badge class="m3-nav-badge" value={String(item.badge)} />
                  )}
                </span>
                <span class="m3-nav-label md-typescale-label-medium">{item.label}</span>
              </button>
            );
          })}
        </div>

        <div class="m3-nav-rail-footer">
          <md-icon-button
            title={props.t.themeStudioBtn}
            aria-label={props.t.themeStudioBtn}
            onClick$={() => props.onOpenThemeStudio$()}
          >
            <Icon name="palette" />
          </md-icon-button>
        </div>
      </nav>

      {/* Compact (< 600px): Material 3 Bottom Navigation Bar + Floating FAB */}
      <div class="m3-compact-fab">
        <md-fab
          variant="primary"
          size="medium"
          aria-label={props.t.analyzeBtn}
          title={props.t.analyzeBtn}
          disabled={props.isBusy || !props.canAnalyze}
          onClick$={() => props.onAnalyze$()}
        >
          <Icon name="play" slot="icon" filled />
        </md-fab>
      </div>

      <nav class="m3-nav-bar" aria-label={props.t.navAriaLabel}>
        {items.map((item) => {
          const active = props.activeDestination === item.id;
          return (
            <button
              key={item.id}
              type="button"
              class={`m3-nav-bar-item ${active ? 'is-active' : ''}`}
              aria-current={active ? 'page' : undefined}
              onClick$={() => props.onNavigate$(item.id)}
            >
              <span class="m3-nav-indicator">
                <md-ripple />
                <md-focus-ring />
                <Icon name={item.icon} filled={active} />
                {item.badge !== undefined && item.badge > 0 && (
                  <md-badge class="m3-nav-badge" value={String(item.badge)} />
                )}
              </span>
              <span class="m3-nav-label md-typescale-label-medium">{item.label}</span>
            </button>
          );
        })}
      </nav>
    </>
  );
});
