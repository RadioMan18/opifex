<script setup lang="ts">
import { onBeforeUnmount, PropType, ref, watch } from 'vue';
import type { OllamaModel } from '@/types/agent';

const PULL_SENTINEL = '__pull__';

const props = defineProps({
  models: { type: Array as PropType<OllamaModel[]>, required: true },
  defaultModel: { type: String, required: true },
  onChange: { type: Function as PropType<(model: string) => void>, required: true },
  onPull: { type: Function as PropType<(modelName: string) => void>, required: true },
  loading: { type: Boolean, required: true },
});

const showPullDialog = ref(false);
const pullName = ref('');
const pullError = ref('');

function openPullDialog() {
  pullName.value = '';
  pullError.value = '';
  showPullDialog.value = true;
}

function closePullDialog() {
  showPullDialog.value = false;
  pullName.value = '';
  pullError.value = '';
}

// WebView2 does not implement window.prompt, so the name is asked for in the
// dialog above. The dropdown's "Pull new model…" entry opens the same dialog
// instead of being passed on as a model name.
function handleModelChange(event: Event) {
  const select = event.target as HTMLSelectElement;
  if (select.value === PULL_SENTINEL) {
    select.value = props.defaultModel;
    openPullDialog();
    return;
  }
  props.onChange(select.value);
}

// Escape is heard on the document, not the dialog: the input is not focused when
// the dialog opens, so a handler bound to the overlay would miss the first press.
function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && showPullDialog.value) {
    event.stopPropagation();
    closePullDialog();
  }
}

watch(showPullDialog, (open) => {
  if (open) document.addEventListener('keydown', handleKeydown);
  else document.removeEventListener('keydown', handleKeydown);
});

onBeforeUnmount(() => document.removeEventListener('keydown', handleKeydown));

function confirmPull() {
  const modelName = pullName.value.trim();
  if (!modelName) {
    pullError.value = 'Model name must not be empty';
    return;
  }
  props.onPull(modelName);
  closePullDialog();
}

function formatSize(bytes: number | null): string {
  if (!bytes) return '';
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) return `(${gb.toFixed(1)} GB)`;
  const mb = bytes / (1024 * 1024);
  return `(${mb.toFixed(1)} MB)`;
}
</script>

<template>
  <div class="model-selector">
    <label class="model-label">Model</label>
    <div class="model-select-wrap">
      <select
        :value="defaultModel"
        class="model-select"
        @change="handleModelChange"
        :disabled="loading"
      >
        <option v-for="m of models" :key="m.name" :value="m.name">
          {{ m.name }}
          <span class="model-size" v-if="m.size">{{ formatSize(m.size) }}</span>
        </option>
        <option :value="PULL_SENTINEL">Pull new model…</option>
      </select>
      <button
        class="btn-pull"
        @click="openPullDialog"
        :disabled="loading"
        title="Pull a new model from Ollama"
      >
        Pull
      </button>
    </div>
    <div v-if="loading" class="loading-indicator">Pulling model…</div>

    <div v-if="showPullDialog" class="modal-overlay" @click.self="closePullDialog">
      <div
        class="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="pull-model-title"
        @click.stop
      >
        <h3 id="pull-model-title">Pull model</h3>
        <div class="form-group">
          <label for="pull-model-name">Model name</label>
          <input
            id="pull-model-name"
            v-model="pullName"
            type="text"
            class="form-input"
            placeholder="llama3.1, mistral, codellama"
            @keyup.enter="confirmPull"
          />
          <p v-if="pullError" class="pull-error" role="alert">{{ pullError }}</p>
        </div>
        <div class="form-actions">
          <button class="btn-cancel" @click="closePullDialog">Cancel</button>
          <button class="btn-primary" @click="confirmPull">Pull</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.model-selector {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.model-label {
  font-size: var(--type-xs);
  font-weight: 600;
  color: var(--text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.model-select-wrap {
  position: relative;
  flex: 1;
}

.model-select {
  width: 100%;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  font-size: var(--type-base);
  background: var(--surface-card);
  color: var(--text-primary);
  min-width: 140px;
  transition: border-color 0.2s, box-shadow 0.2s;
}

.model-select:focus {
  outline: none;
  border-color: var(--border-focus);
  box-shadow: 0 0 0 3px rgba(123, 179, 232, 0.1);
}

.model-size {
  font-size: var(--type-xs);
  color: var(--text-muted);
  margin-left: var(--space-2);
}

.btn-pull {
  padding: var(--space-2);
  background: var(--surface-card);
  color: var(--text-primary);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  cursor: pointer;
  transition: background 0.2s, border-color 0.2s;
}

.btn-pull:hover:not(:disabled) {
  background: var(--surface-hover);
  border-color: var(--border-hover);
}

.btn-pull:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.loading-indicator {
  font-size: var(--type-xs);
  color: var(--primary);
  animation: pulse 1.5s infinite;
}

.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.4);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
  backdrop-filter: blur(4px);
}

.modal {
  background: var(--surface-card);
  padding: var(--space-6);
  border-radius: var(--radius-lg);
  min-width: 380px;
  max-width: 520px;
  box-shadow: var(--shadow-lg);
  border: 1px solid var(--border);
}

.modal h3 {
  margin: 0 0 var(--space-5) 0;
  font-size: var(--type-lg);
  font-weight: 600;
  color: var(--text-primary);
  letter-spacing: -0.01em;
}

.form-group {
  margin-bottom: var(--space-4);
}

.form-group label {
  display: block;
  font-size: var(--type-xs);
  font-weight: 600;
  color: var(--text-secondary);
  margin-bottom: var(--space-1);
  letter-spacing: 0.02em;
}

.form-input {
  width: 100%;
  padding: var(--space-3) var(--space-4);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  font-size: var(--type-base);
  font-family: inherit;
  background: var(--surface-card);
  color: var(--text-primary);
  transition: border-color 0.2s, box-shadow 0.2s;
}

.form-input:focus {
  outline: none;
  border-color: var(--border-focus);
  box-shadow: 0 0 0 3px rgba(37, 99, 235, 0.1);
}

.pull-error {
  margin: var(--space-2) 0 0;
  font-size: var(--type-sm);
  color: var(--danger, #b42318);
}

.form-actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-3);
  margin-top: var(--space-5);
}

.btn-cancel {
  padding: var(--space-2) var(--space-5);
  font-size: var(--type-sm);
  background: var(--surface-card);
  color: var(--text-secondary);
  border: 1px solid var(--border);
  border-radius: var(--radius-md);
  cursor: pointer;
  font-weight: 500;
  transition: all 0.2s;
}

.btn-cancel:hover {
  background: var(--surface-hover);
}

.btn-primary {
  padding: 0.72rem 1.15rem;
  background: var(--primary);
  color: var(--primary-fg);
  border: 1px solid var(--primary);
  border-radius: var(--radius-md);
  cursor: pointer;
  font-weight: 600;
  box-shadow: 0 6px 16px rgba(11, 99, 217, 0.22);
}

.btn-primary:hover {
  background: var(--primary-hover);
  border-color: var(--primary-hover);
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}
</style>
