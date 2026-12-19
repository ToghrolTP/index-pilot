import { component$, type PropFunction } from '@builder.io/qwik';
import { formatCompactRows } from '../lib/format';
import type { UiMessages } from '../lib/i18n';
import type { PresetQuery, SchemaContext } from '../lib/types';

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
  const { t, activeTab, presets, selectedPresetId, schema, isBusy } = props;
  const tables = schema?.tables ?? [];

  return (
    <aside class="ring-island" aria-label={t.presetsTab}>
      <div class="ring-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'presets'}
          class={`ring-tab ${activeTab === 'presets' ? 'is-selected' : ''}`}
          onClick$={() => props.onTabChange$('presets')}
        >
          <span>{t.presetsTab}</span>
          <span class="ring-tab-counter">{presets.length}</span>
        </button>

        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'schema'}
          class={`ring-tab ${activeTab === 'schema' ? 'is-selected' : ''}`}
          onClick$={() => props.onTabChange$('schema')}
        >
          <span>{t.schemaTab}</span>
          <span class="ring-tab-counter">{tables.length}</span>
        </button>
      </div>

      <div class="ring-island-content is-flush">
        {activeTab === 'presets' ? (
          presets.length === 0 ? (
            <p class="ring-muted ring-text-small app-empty">{t.presetsEmpty}</p>
          ) : (
            <div class="ring-list">
              {presets.map((preset) => (
                <button
                  key={preset.id}
                  type="button"
                  disabled={isBusy}
                  class={`ring-list-item app-stack-tight ${preset.id === selectedPresetId ? 'is-selected' : ''}`}
                  onClick$={() => props.onSelectPreset$(preset.id)}
                >
                  <div class="preset-title ring-ltr">{preset.title}</div>
                  <div class="preset-desc ring-ltr">{preset.description}</div>
                </button>
              ))}
            </div>
          )
        ) : tables.length === 0 ? (
          <p class="ring-muted ring-text-small app-empty">{t.schemaEmpty}</p>
        ) : (
          <div class="schema-list">
            {tables.map((table) => {
              const optCount = table.indexes.filter((i) => i.is_optimizer_managed).length;
              return (
                <details key={table.name} class="schema-item">
                  <summary>
                    <span class="ring-mono ring-ltr">{table.name}</span>
                    <span class="app-row">
                      {optCount > 0 && (
                        <span class="ring-tag ring-tag-success">
                          {optCount} {t.optimizerIndexBadge}
                        </span>
                      )}
                      <span class="ring-tag ring-mono ring-ltr">
                        {formatCompactRows(table.estimated_rows)}
                      </span>
                    </span>
                  </summary>

                  <h4 class="ring-h4 schema-subheading">{t.columnsLabel}</h4>
                  {table.columns.map((col) => (
                    <div key={col.name} class="schema-row ring-ltr">
                      <span class="ring-mono">
                        {col.name}{' '}
                        {col.is_primary_key && (
                          <span class="ring-tag ring-tag-warning">{t.primaryKeyBadge}</span>
                        )}
                      </span>
                      <span class="ring-mono ring-muted">{col.data_type}</span>
                    </div>
                  ))}

                  <h4 class="ring-h4 schema-subheading">{t.indexesLabel}</h4>
                  {table.indexes.map((idx) => (
                    <div key={idx.index_name} class="schema-row ring-ltr">
                      <span class="ring-mono">{idx.index_name}</span>
                      {idx.is_optimizer_managed && (
                        <span class="ring-tag ring-tag-success">{t.optimizerIndexBadge}</span>
                      )}
                    </div>
                  ))}
                </details>
              );
            })}
          </div>
        )}
      </div>
    </aside>
  );
});
