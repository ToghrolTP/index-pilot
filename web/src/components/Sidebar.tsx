import { component$, type PropFunction } from '@builder.io/qwik';
import type { MdTabs } from '@material/web/tabs/tabs.js';
import { formatCompactRows } from '../lib/format';
import type { UiMessages } from '../lib/i18n';
import type { PresetQuery, SchemaContext } from '../lib/types';
import { Icon } from './Icon';

export interface SidebarProps {
  t: UiMessages;
  activeTab: 'presets' | 'schema';
  presets: PresetQuery[];
  selectedPresetId: string | null;
  schema: SchemaContext | null;
  isBusy: boolean;
  onTabChange$: PropFunction<(next: 'presets' | 'schema') => void>;
  onSelectPreset$: PropFunction<(presetId: string) => void>;
}

export const Sidebar = component$<SidebarProps>((props) => {
  const {
    t,
    activeTab,
    presets,
    selectedPresetId,
    schema,
    isBusy,
    onTabChange$,
    onSelectPreset$,
  } = props;
  const tables = schema?.tables ?? [];
  const activeTabIndex = activeTab === 'presets' ? 0 : 1;

  return (
    <aside class="m3-supporting-pane" aria-label={t.presetsHeading}>
      <md-filled-card class="m3-pane-card">
        <md-tabs
          class="m3-pane-tabs"
          activeTabIndex={activeTabIndex}
          aria-label={t.presetsHeading}
          onChange$={(_, el: MdTabs) => {
            const next = el.activeTabIndex === 1 ? 'schema' : 'presets';
            if (next !== activeTab) {
              void onTabChange$(next);
            }
          }}
        >
          <md-primary-tab
            id="sidebar-tab-presets"
            inline-icon
            active={activeTab === 'presets'}
            aria-controls="sidebar-panel-presets"
          >
            <Icon name="code" slot="icon" filled={activeTab === 'presets'} />
            <span class="m3-tab-label-row">
              <span>{t.presetsTab}</span>
              <span class="m3-count-pill tabular-nums">{presets.length}</span>
            </span>
          </md-primary-tab>

          <md-primary-tab
            id="sidebar-tab-schema"
            inline-icon
            active={activeTab === 'schema'}
            aria-controls="sidebar-panel-schema"
          >
            <Icon name="table" slot="icon" filled={activeTab === 'schema'} />
            <span class="m3-tab-label-row">
              <span>{t.schemaTab}</span>
              <span class="m3-count-pill tabular-nums">{tables.length}</span>
            </span>
          </md-primary-tab>
        </md-tabs>

        <div class="m3-pane-scroll">
          {activeTab === 'presets' ? (
            <div
              id="sidebar-panel-presets"
              role="tabpanel"
              aria-labelledby="sidebar-tab-presets"
            >
              <h2 class="sr-only">{t.presetsHeading}</h2>
              {presets.length === 0 ? (
                <p class="m3-empty-note md-typescale-body-medium">{t.presetsEmpty}</p>
              ) : (
                <md-list class="m3-preset-list">
                  {presets.map((preset, idx) => {
                    const selected = preset.id === selectedPresetId;
                    return (
                      <div key={preset.id} class="m3-list-entry">
                        <md-list-item
                          type="button"
                          disabled={isBusy}
                          class={`m3-preset-item ${selected ? 'is-selected' : ''}`}
                          aria-current={selected ? 'true' : undefined}
                          onClick$={() => onSelectPreset$(preset.id)}
                        >
                          <Icon name="code" slot="start" filled={selected} />
                          <div slot="headline" class="ltr-isolate m3-preset-headline">
                            {preset.title}
                          </div>
                          <div slot="supporting-text" class="ltr-isolate m3-preset-supporting">
                            {preset.description}
                          </div>
                        </md-list-item>
                        {idx < presets.length - 1 && <md-divider inset />}
                      </div>
                    );
                  })}
                </md-list>
              )}
            </div>
          ) : (
            <div
              id="sidebar-panel-schema"
              role="tabpanel"
              aria-labelledby="sidebar-tab-schema"
            >
              <h2 class="sr-only">{t.schemaHeading}</h2>
              {tables.length === 0 ? (
                <p class="m3-empty-note md-typescale-body-medium">{t.schemaEmpty}</p>
              ) : (
                <div class="m3-schema-list">
                  {tables.map((table) => {
                    const optCount = table.indexes.filter((i) => i.is_optimizer_managed).length;
                    return (
                      <md-outlined-card key={table.name} class="m3-schema-card">
                        <details class="m3-schema-details-box">
                          <summary class="m3-schema-summary">
                            <md-ripple />
                            <md-focus-ring inward />
                            <span class="m3-inline-cluster">
                              <Icon name="caret-down" class="m3-schema-caret" />
                              <span class="mono ltr-isolate md-typescale-title-small">
                                {table.name}
                              </span>
                            </span>
                            <span class="m3-inline-cluster">
                              {optCount > 0 && (
                                <span class="m3-tonal-pill is-primary md-typescale-label-small tabular-nums">
                                  {optCount} {t.optimizerIndexBadge}
                                </span>
                              )}
                              <span class="m3-tonal-pill md-typescale-label-small tabular-nums ltr-isolate">
                                {formatCompactRows(table.estimated_rows)}
                              </span>
                            </span>
                          </summary>

                          <div class="m3-schema-body">
                            <md-divider />
                            <span class="m3-overline md-typescale-label-small">
                              {t.columnsLabel}
                            </span>
                            <div class="m3-schema-rows">
                              {table.columns.map((col) => (
                                <div key={col.name} class="m3-schema-row ltr-isolate">
                                  <span class="m3-inline-cluster">
                                    <span class="mono md-typescale-body-small">{col.name}</span>
                                    {col.is_primary_key && (
                                      <span class="m3-tonal-pill is-warning md-typescale-label-small">
                                        {t.primaryKeyBadge}
                                      </span>
                                    )}
                                  </span>
                                  <span class="mono m3-schema-type md-typescale-body-small">
                                    {col.data_type}
                                  </span>
                                </div>
                              ))}
                            </div>

                            <span class="m3-overline md-typescale-label-small">
                              {t.indexesLabel}
                            </span>
                            <div class="m3-schema-rows">
                              {table.indexes.map((idx) => (
                                <div key={idx.index_name} class="m3-schema-row ltr-isolate">
                                  <span class="mono md-typescale-body-small m3-index-name">
                                    {idx.index_name}
                                  </span>
                                  {idx.is_optimizer_managed && (
                                    <span class="m3-tonal-pill is-primary md-typescale-label-small">
                                      {t.optimizerIndexBadge}
                                    </span>
                                  )}
                                </div>
                              ))}
                            </div>
                          </div>
                        </details>
                      </md-outlined-card>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>
      </md-filled-card>
    </aside>
  );
});
