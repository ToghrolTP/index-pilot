import { component$, type PropFunction } from '@builder.io/qwik';
import { formatCompactRows } from '../lib/format';
import type { UiMessages } from '../lib/i18n';
import type { PresetQuery, SchemaContext } from '../lib/types';

export interface SidebarProps {
  t: UiMessages;
  presets: PresetQuery[];
  selectedPresetId: string | null;
  schema: SchemaContext | null;
  isBusy: boolean;
  onSelectPreset$: PropFunction<(presetId: string) => void>;
}

export const Sidebar = component$<SidebarProps>((props) => {
  const { t, presets, selectedPresetId, schema, isBusy, onSelectPreset$ } = props;
  const tables = schema?.tables ?? [];

  return (
    <aside class="g-sidebar">
      <section class="g-card">
        <div class="g-card-header">
          <h2 class="g-card-title">{t.presetsHeading}</h2>
          <span class="g-label tabular-nums">{presets.length}</span>
        </div>

        {presets.length === 0 ? (
          <p class="g-empty-state">{t.presetsEmpty}</p>
        ) : (
          <div class="g-preset-list">
            {presets.map((preset) => {
              const selected = preset.id === selectedPresetId;
              return (
                <button
                  key={preset.id}
                  type="button"
                  disabled={isBusy}
                  class={`g-card-selectable ${selected ? 'is-selected' : ''}`}
                  onClick$={() => onSelectPreset$(preset.id)}
                >
                  <span class="g-preset-title ltr-isolate">{preset.title}</span>
                  <span class="g-preset-desc ltr-isolate">{preset.description}</span>
                </button>
              );
            })}
          </div>
        )}
      </section>

      <section class="g-card">
        <div class="g-card-header">
          <h2 class="g-card-title">{t.schemaHeading}</h2>
          <span class="g-label tabular-nums">{tables.length}</span>
        </div>

        {tables.length === 0 ? (
          <p class="g-empty-state">{t.schemaEmpty}</p>
        ) : (
          <div class="g-schema-list">
            {tables.map((table) => {
              const optCount = table.indexes.filter((i) => i.is_optimizer_managed).length;
              return (
                <details key={table.name} class="g-schema-table">
                  <summary class="g-schema-summary">
                    <span class="mono ltr-isolate">{table.name}</span>
                    <span class="g-topbar-group">
                      {optCount > 0 && (
                        <span class="g-label g-label-info tabular-nums">
                          {optCount} {t.optimizerIndexBadge}
                        </span>
                      )}
                      <span class="g-label tabular-nums ltr-isolate">
                        {formatCompactRows(table.estimated_rows)}
                      </span>
                    </span>
                  </summary>

                  <div class="g-schema-details">
                    <span class="g-card-subtitle">{t.columnsLabel}</span>
                    {table.columns.map((col) => (
                      <div key={col.name} class="g-schema-col ltr-isolate">
                        <span>
                          <span class="mono">{col.name}</span>{' '}
                          {col.is_primary_key && (
                            <span class="g-label g-label-warning">{t.primaryKeyBadge}</span>
                          )}
                        </span>
                        <span class="mono g-schema-type">{col.data_type}</span>
                      </div>
                    ))}

                    <span class="g-card-subtitle">{t.indexesLabel}</span>
                    {table.indexes.map((idx) => (
                      <div key={idx.index_name} class="g-schema-col ltr-isolate">
                        <span class="mono">{idx.index_name}</span>
                        {idx.is_optimizer_managed && (
                          <span class="g-label g-label-info">{t.optimizerIndexBadge}</span>
                        )}
                      </div>
                    ))}
                  </div>
                </details>
              );
            })}
          </div>
        )}
      </section>
    </aside>
  );
});
