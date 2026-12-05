<template>
  <div class="run-control p-4 bg-slate-900 border-t border-slate-800 text-slate-200">
    <div class="flex items-center justify-between mb-3">
      <h3 class="text-sm font-semibold">Run Control</h3>
      <span
        :class="[
          'text-xs font-mono px-2 py-1 rounded',
          runStatus ? runStatusColor(runStatus) : 'bg-slate-700 text-slate-300',
        ]"
      >
        {{ runStatusLabel }}
      </span>
    </div>

    <div class="flex gap-2">
      <button
        @click="run"
        class="flex-1 px-3 py-2 bg-sky-600 hover:bg-sky-500 disabled:bg-slate-700 disabled:text-slate-400 text-white rounded-lg text-sm font-medium transition-colors"
        :disabled="!canRun || isRunning"
        :title="canRun ? 'Validate this canvas, then simulate it' : 'The canvas has no blocks to run'"
      >
        {{ isRunning ? 'Simulating…' : 'Run simulation' }}
      </button>
    </div>

    <p v-if="!canRun" class="mt-2 text-[11px] text-slate-500">
      Add a block to the canvas to simulate it.
    </p>

    <div v-if="runError" class="mt-3 p-2.5 rounded bg-red-500/10 border border-red-500/20 text-red-400 text-xs">
      {{ runError }}
    </div>

    <ul v-if="blockingIssues.length" class="mt-3 space-y-1">
      <li
        v-for="issue in blockingIssues"
        :key="`${issue.code}:${issue.nodePath ?? ''}:${issue.message}`"
        class="px-2 py-1.5 rounded bg-red-500/10 border border-red-500/20 text-red-300 text-[11px]"
      >
        <span class="font-semibold">{{ issue.code }}</span>
        <span v-if="issue.nodePath" class="text-red-400/70"> · {{ nodeLabel(issue.nodePath) }}</span>
        <br />
        {{ issue.message }}
        <span v-if="issue.suggestion" class="block text-red-400/70">{{ issue.suggestion }}</span>
      </li>
    </ul>

    <ul v-else-if="warningIssues.length" class="mt-3 space-y-1">
      <li
        v-for="issue in warningIssues"
        :key="`${issue.code}:${issue.nodePath ?? ''}:${issue.message}`"
        class="px-2 py-1.5 rounded bg-amber-500/10 border border-amber-500/20 text-amber-300 text-[11px]"
      >
        <span class="font-semibold">{{ issue.code }}</span> {{ issue.message }}
      </li>
    </ul>

    <div
      v-if="graphStore.runSummary"
      class="mt-3 flex items-start justify-between gap-3 p-2.5 rounded bg-slate-800 border border-slate-700 text-slate-300 text-xs"
    >
      <span>{{ graphStore.runSummary }}</span>
      <button class="text-slate-400 hover:text-slate-200" @click="clearPaint">Clear</button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { useGraphStore } from '@/stores/graphStore';
import { runSimulation } from '@/services/simulation';
import type { ValidationError } from '@/types/agent';

const graphStore = useGraphStore();

const isRunning = ref(false);
const runStatus = ref<'succeeded' | 'failed' | 'cancelled' | null>(null);
const runError = ref<string | null>(null);
const validationIssues = ref<ValidationError[]>([]);

const canRun = computed(() => !!graphStore.graph && graphStore.graph.nodes.length > 0);
const blockingIssues = computed(() =>
  validationIssues.value.filter((issue) => issue.severity === 'error')
);
const warningIssues = computed(() =>
  validationIssues.value.filter((issue) => issue.severity === 'warning')
);

async function run() {
  const graph = graphStore.graph;
  if (!graph || !graph.nodes.length || isRunning.value) return;

  isRunning.value = true;
  runError.value = null;
  runStatus.value = null;
  validationIssues.value = [];

  try {
    const outcome = await runSimulation(graph, graphStore.blocks, graphStore.disabledNodeIds);

    validationIssues.value = outcome.validationIssues;
    // The canvas shows the validator's verdict, which is about the graph's
    // structure: a node failing at run time leaves the graph valid and belongs
    // in the run summary instead.
    graphStore.setValidationResult({
      valid: outcome.validationValid,
      errors: outcome.validationIssues,
      graphHash: '',
    });
    graphStore.setRunVisual(
      outcome.nodeStates,
      outcome.edgeStates,
      outcome.summary,
      outcome.nodeResults
    );
    runStatus.value = outcome.blocked ? 'failed' : outcome.runStatus;
  } catch (e: unknown) {
    runError.value = e instanceof Error ? e.message : String(e);
    runStatus.value = 'failed';
  } finally {
    isRunning.value = false;
  }
}

function clearPaint() {
  graphStore.clearRunVisual();
  graphStore.setValidationResult(null);
  validationIssues.value = [];
  runError.value = null;
  runStatus.value = null;
}

function nodeLabel(nodeId: string): string {
  const node = graphStore.graph?.nodes.find((candidate) => candidate.id === nodeId);
  if (!node) return nodeId;
  const block = graphStore.blocks.find((candidate) => candidate.id === node.blockId);
  return block ? block.name : node.blockId;
}

const runStatusLabel = computed(() => {
  if (isRunning.value) return 'Running';
  switch (runStatus.value) {
    case 'succeeded': return 'Succeeded';
    case 'failed': return 'Failed';
    case 'cancelled': return 'Cancelled';
    default: return 'Idle';
  }
});

function runStatusColor(status: string): string {
  switch (status) {
    case 'succeeded': return 'bg-green-500/20 text-green-400';
    case 'failed': return 'bg-red-500/20 text-red-400';
    case 'running': return 'bg-blue-500/20 text-blue-400';
    case 'cancelled': return 'bg-yellow-500/20 text-yellow-400';
    default: return 'bg-slate-700 text-slate-300';
  }
}
</script>

<style scoped>
</style>
