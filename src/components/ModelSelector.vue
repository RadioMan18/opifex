<script setup lang="ts">
import { nextTick, onBeforeUnmount, PropType, ref, watch } from 'vue';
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
const nameInput = ref<HTMLInputElement | null>(null);

function openPullDialog() {
  pullName.value = '';
  pullError.value = '';
  showPullDialog.value = true;
  // The field is the only thing to do in this dialog, so start the typing there.
  void nextTick(() => nameInput.value?.focus());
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
            ref="nameInput"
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

/* A row, not a block: the select and the Pull button share one line. With the
   spacing tokens live, the select finally has its 8px/12px padding and grew
   211px inside a 211px wrapper, which pushed Pull onto a second line and out of
   the 64px top bar. The select keeps a 140px floor and shrinks to make room. */
.model-select-wrap {
  position: relative;
  flex: 1;
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.model-select {
  flex: 1 1 auto;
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

/* The app's spacing, radius and type tokens are declared in App.vue's scoped
   `:root` block, which never matches `html`, so `var(--space-6)` resolves to
   nothing. These values are written out with the token as a fallback: correct
   today, and still themed if the tokens are ever moved somewhere global. */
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
  background: var(--surface-card, #111827);
  padding: var(--space-6, 1.5rem);
  border-radius: var(--radius-lg, 12px);
  /* 380px on a desktop, the viewport minus a margin on a narrow window. */
  width: min(380px, calc(100vw - 2rem));
  max-width: 520px;
  box-shadow: var(--shadow-lg, 0 18px 40px rgba(0, 0, 0, 0.6));
  border: 1px solid var(--border, #243247);
}

.modal h3 {
  margin: 0 0 var(--space-5, 1.25rem) 0;
  font-size: var(--type-lg, 1.125rem);
  font-weight: 600;
  color: var(--text-primary, #f3f7ff);
  letter-spacing: -0.01em;
}

.form-group {
  margin-bottom: var(--space-4, 1rem);
}

.form-group label {
  display: block;
  font-size: var(--type-xs, 0.75rem);
  font-weight: 600;
  color: var(--text-secondary, #b4c0d2);
  margin-bottom: var(--space-1, 0.25rem);
  letter-spacing: 0.02em;
}

.form-input {
  width: 100%;
  box-sizing: border-box;
  padding: var(--space-3, 0.75rem) var(--space-4, 1rem);
  border: 1px solid var(--border, #243247);
  border-radius: var(--radius-md, 8px);
  font-size: var(--type-base, 1rem);
  font-family: inherit;
  background: var(--surface-card, #111827);
  color: var(--text-primary, #f3f7ff);
  transition: border-color 0.2s, box-shadow 0.2s;
}

.form-input:focus {
  outline: none;
  border-color: var(--border-focus, #3b82f6);
  box-shadow: 0 0 0 3px rgba(59, 130, 246, 0.25);
}

.pull-error {
  margin: var(--space-2, 0.5rem) 0 0;
  font-size: var(--type-sm, 0.875rem);
  color: var(--danger, #ef4444);
}

.form-actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-3, 0.75rem);
  margin-top: var(--space-5, 1.25rem);
}

.btn-cancel {
  padding: var(--space-2, 0.5rem) var(--space-5, 1.25rem);
  font-size: var(--type-sm, 0.875rem);
  background: var(--surface-card, #111827);
  color: var(--text-secondary, #b4c0d2);
  border: 1px solid var(--border, #243247);
  border-radius: var(--radius-md, 8px);
  cursor: pointer;
  font-weight: 500;
  transition: all 0.2s;
}

.btn-cancel:hover {
  background: var(--surface-hover, #1f2937);
}

.btn-primary {
  padding: 0.72rem 1.15rem;
  background: var(--primary, #0b63d9);
  color: var(--primary-fg, #ffffff);
  border: 1px solid var(--primary, #0b63d9);
  border-radius: var(--radius-md, 8px);
  cursor: pointer;
  font-weight: 600;
  box-shadow: 0 6px 16px rgba(11, 99, 217, 0.22);
}

.btn-primary:hover {
  background: var(--primary-hover, #2563eb);
  border-color: var(--primary-hover, #2563eb);
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}
</style>
