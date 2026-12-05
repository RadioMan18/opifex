<template>
  <div
    class="p-4 bg-slate-900 border-t border-slate-800 text-slate-200 h-full flex flex-col"
  >
    <div class="flex items-center justify-between mb-2">
      <h3 class="text-sm font-semibold">Node Inspector</h3>
      <span
        v-if="node"
        class="text-xs text-slate-400 truncate max-w-[200px]"
        :title="nodeId"
      >
        {{ nodeId ?? '' }}
      </span>
    </div>

    <div v-if="!node" class="flex-1 flex items-center justify-center">
      <p class="text-slate-500 text-sm">Select a node to configure</p>
    </div>

    <div v-else class="flex-1 overflow-y-auto space-y-4">
      <div class="p-3 rounded bg-slate-800/50 border border-slate-700/50">
        <div class="flex items-center gap-2 mb-2">
          <span
            class="w-2 h-2 rounded-full"
            :style="{ backgroundColor: blockColor(node.block.kind ?? 'utility') }"
          ></span>
          <span class="text-xs font-medium text-slate-200">
            {{ node.block.name }}
          </span>
          <span class="text-[10px] text-slate-500 uppercase tracking-tighter">
            {{ node.block.kind }}
          </span>
        </div>
        <p
          v-if="node.block.description"
          class="text-[10px] text-slate-400 mb-2"
        >
          {{ node.block.description }}
        </p>
      </div>

      <!-- What the last simulation did with this block -->
      <div v-if="simulation" class="p-3 rounded bg-slate-800/50 border border-slate-700/50">
        <div class="flex items-center justify-between mb-2">
          <h4 class="text-xs font-bold text-slate-400 uppercase tracking-wider">
            Last simulation
          </h4>
          <span
            :class="['text-[10px] font-mono px-1.5 py-0.5 rounded', simulationStateClass(simulation.status)]"
          >
            {{ simulation.status }}
          </span>
        </div>
        <p v-if="simulation.error" class="text-[10px] text-red-400 break-words">
          {{ simulation.error }}
        </p>
        <pre
          v-if="simulationOutput"
          class="mt-2 max-h-40 overflow-auto rounded bg-black/60 p-2 text-[10px] font-mono text-slate-300 whitespace-pre-wrap break-words"
        >{{ simulationOutput }}</pre>
        <p v-else-if="!simulation.error" class="text-[10px] text-slate-500">
          This block returned no output.
        </p>
        <p v-if="simulationTokens" class="mt-1 text-[10px] text-slate-500">
          Tokens: {{ simulationTokens }}
        </p>
        <!-- Keep the value this run produced, so it can stand in for a real
             input on the next one. Pins are keyed by the block's output port. -->
        <div v-if="simulation && simulationOutput" class="mt-2 flex flex-wrap items-center gap-2">
          <label :for="`pin-port-${nodeId}`" class="text-[10px] text-slate-400">Pin output</label>
          <select
            v-if="pinPorts.length > 0"
            :id="`pin-port-${nodeId}`"
            v-model="pinPortId"
            class="bg-slate-950 border border-slate-600 rounded px-1.5 py-1 text-[10px] text-slate-200 focus:border-indigo-500 focus:outline-none"
          >
            <option v-for="port of pinPorts" :key="port.id" :value="port.id">
              {{ port.name }}
            </option>
          </select>
          <span v-else class="text-[10px] text-slate-500">This block has no output port.</span>
          <button
            class="pin-output px-2 py-1 text-[10px] rounded bg-indigo-600 hover:bg-indigo-500 text-white disabled:opacity-40"
            :disabled="pinning || !agentId || !pinPortId"
            :title="agentId ? 'Keep this value for the node and port' : 'Open an agent to pin its output'"
            @click="pinOutput"
          >
            {{ pinning ? 'Pinning…' : 'Pin' }}
          </button>
          <span v-if="pinMessage" class="text-[10px] text-emerald-400">{{ pinMessage }}</span>
          <span v-if="pinError" class="text-[10px] text-red-400">{{ pinError }}</span>
        </div>
      </div>

      <!-- Input mapping (Gumloop: mapping happens inside the node, not on edges) -->
      <div v-if="node.block.inputs.length > 0">
        <h4 class="text-xs font-bold text-slate-400 uppercase tracking-wider mb-3">
          Input Mapping
        </h4>
        <div class="space-y-2">
          <template v-for="input in node.block.inputs" :key="input.id">
            <div
              class="p-2 rounded border bg-slate-800/50 border-slate-700/50"
            >
              <div class="flex items-center justify-between mb-1">
                <label
                  class="text-xs font-medium text-slate-300"
                  :for="`input-map-${input.id}`"
                >
                  {{ input.name }}
                </label>
                <span
                  v-if="input.required"
                  class="text-[10px] text-red-400 font-bold"
                >
                  required
                </span>
              </div>
              <select
                :id="`input-map-${input.id}`"
                v-model="inputMappings[input.id]"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                @change="
                  updateInputMapping(input.id, (($event.target as HTMLSelectElement)!).value)
                "
              >
                <option value="">None</option>
                <template v-for="upstream in upstreamNodes" :key="upstream.node.id">
                  <template v-for="out in upstream.block.outputs" :key="out.id">
                    <option :value="`${upstream.node.id}:${out.id}`">
                      {{ upstream.block.name }} → {{ out.name }}
                    </option>
                  </template>
                </template>
              </select>
              <p v-if="input.description" class="text-[10px] text-slate-500 mt-1">
                {{ input.description }}
              </p>
            </div>
          </template>
        </div>
      </div>

      <div v-if="node.block.parameters.length > 0">
        <h4 class="text-xs font-bold text-slate-400 uppercase tracking-wider mb-3">
          Parameters
        </h4>
        <div class="space-y-3">
          <template v-for="param in node.block.parameters" :key="param.id">
            <div
              :class="[
                'p-2.5 rounded border',
                param.sensitive
                  ? 'bg-slate-800/30 border-slate-700'
                  : 'bg-slate-800/50 border-slate-700/50',
              ]"
            >
              <div class="flex items-center justify-between mb-1">
                <label
                  class="text-xs font-medium text-slate-300"
                  :for="`param-${param.id}`"
                >
                  {{ param.label }}
                </label>
                <span
                  v-if="param.required"
                  class="text-[10px] text-red-400 font-bold"
                >
                  required
                </span>
              </div>

              <input
                v-if="param.type === 'string'"
                :id="`param-${param.id}`"
                :value="workingValues[param.id] ?? ''"
                type="text"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                :placeholder="String(param.defaultValue ?? '')"
                @input="updateParameter(param.id, (($event.target as HTMLInputElement)!).value)"
              />

              <textarea
                v-else-if="param.type === 'textarea'"
                :id="`param-${param.id}`"
                :value="String(workingValues[param.id] ?? '')"
                rows="3"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                :placeholder="String(param.defaultValue ?? '')"
                @input="updateParameter(param.id, (($event.target as HTMLTextAreaElement)!).value)"
              ></textarea>

              <input
                v-else-if="param.type === 'number'"
                :id="`param-${param.id}`"
                :value="workingValues[param.id] ?? ''"
                type="number"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                :placeholder="String(param.defaultValue ?? '')"
                @input="updateParameter(param.id, Number((($event.target as HTMLInputElement)!).value))"
              />

              <label
                v-else-if="param.type === 'boolean'"
                class="flex items-center gap-2 cursor-pointer"
              >
                <input
                  :id="`param-${param.id}`"
                  :checked="Boolean(workingValues[param.id])"
                  type="checkbox"
                  class="rounded bg-slate-900 border-slate-600 text-indigo-600 focus:ring-indigo-500"
                  @change="updateParameter(param.id, (($event.target as HTMLInputElement)!).checked)"
                />
                <span class="text-xs text-slate-300">
                  {{ workingValues[param.id] ? 'Enabled' : 'Disabled' }}
                </span>
              </label>

              <select
                v-else-if="param.type === 'select'"
                :id="`param-${param.id}`"
                :value="workingValues[param.id] ?? ''"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                @change="updateParameter(param.id, (($event.target as HTMLSelectElement)!).value)"
              >
                <option
                  v-for="opt in param.options ?? []"
                  :key="opt"
                  :value="opt"
                >
                  {{ opt }}
                </option>
              </select>

              <div
                v-else-if="param.type === 'multi-select'"
                class="flex flex-wrap gap-1"
              >
                <button
                  v-for="opt in param.options ?? []"
                  :key="opt"
                  :class="[
                    'px-2 py-1 text-xs rounded border',
                    isSelected(param.id, opt)
                      ? 'bg-indigo-600 border-indigo-500 text-white'
                      : 'bg-slate-800 border-slate-700 text-slate-300',
                  ]"
                  @click="toggleOption(param.id, opt)"
                >
                  {{ opt }}
                </button>
              </div>

              <textarea
                v-else-if="param.type === 'code'"
                :id="`param-${param.id}`"
                :value="String(workingValues[param.id] ?? '')"
                rows="6"
                class="w-full bg-black border border-slate-600 rounded px-2 py-1.5 text-xs font-mono text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                :placeholder="String(param.defaultValue ?? '')"
                spellcheck="false"
                @input="updateParameter(param.id, (($event.target as HTMLTextAreaElement)!).value)"
              ></textarea>

              <input
                v-else-if="param.type === 'credential'"
                :id="`param-${param.id}`"
                :value="String(workingValues[param.id] ?? '')"
                type="password"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                placeholder="••••••••"
                @input="updateParameter(param.id, (($event.target as HTMLInputElement)!).value)"
              />

              <input
                v-else
                :id="`param-${param.id}`"
                :value="workingValues[param.id] ?? ''"
                type="text"
                class="w-full bg-slate-950 border border-slate-600 rounded px-2 py-1.5 text-xs text-slate-200 focus:border-indigo-500 focus:outline-none transition-colors"
                :placeholder="String(param.defaultValue ?? '')"
                @input="updateParameter(param.id, (($event.target as HTMLInputElement)!).value)"
              />
            </div>
            <p v-if="param.description" class="text-[10px] text-slate-500 mt-1">
              {{ param.description }}
            </p>
          </template>
        </div>
      </div>

      <div v-else class="p-3 rounded bg-slate-800/20 border border-slate-800">
        <p class="text-[10px] text-slate-500 text-center">
          No configurable parameters
        </p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useGraphStore } from '@/stores/graphStore';
import { pinAgentData } from '@/services/ipc';
import type { BlockDefinition } from '@/types/agent';

const store = useGraphStore();

const props = defineProps<{
  nodeId: string | undefined;
  agentId?: string;
}>();

const graph = computed(() => store.graph);
const blocks = computed(() => store.blocks);

const node = computed(() => {
  if (!props.nodeId || !graph.value) return null;
  const n = graph.value.nodes.find((nd) => nd.id === props.nodeId);
  if (!n) return null;
  const block = blocks.value.find((b) => b.id === n.blockId);
  if (!block) return null;
  return { ...n, block } as { id: string; blockId: string; blockVersion: number; position: { x: number; y: number }; parameters: Record<string, unknown>; subGraph?: any; isCollapsed: boolean; block: BlockDefinition };
});

// Result of the last simulation for this node, if the run reached it.
const simulation = computed(() =>
  props.nodeId ? store.runNodeResults[props.nodeId] ?? null : null
);

const simulationOutput = computed(() => {
  const output = simulation.value?.output;
  if (output === null || output === undefined) return '';
  return typeof output === 'string' ? output : JSON.stringify(output, null, 2);
});

const simulationTokens = computed(() => {
  const result = simulation.value;
  if (!result) return '';
  const parts: string[] = [];
  if (result.tokensIn !== null) parts.push(`${result.tokensIn} in`);
  if (result.tokensOut !== null) parts.push(`${result.tokensOut} out`);
  return parts.join(' · ');
});

// Pinning: the last simulation's output is stored against the agent and the
// output port of this block. The canvas graph is session-only, so there is no
// graph row to own a pin; the agent is the owner.
const pinPorts = computed(() => node.value?.block.outputs ?? []);
const pinPortId = ref(pinPorts.value[0]?.id ?? '');
const pinning = ref(false);
const pinMessage = ref<string | null>(null);
const pinError = ref<string | null>(null);

async function pinOutput() {
  if (!props.agentId || !props.nodeId || !simulation.value || !pinPortId.value) return;

  pinning.value = true;
  pinMessage.value = null;
  pinError.value = null;
  try {
    await pinAgentData({
      agent_id: props.agentId,
      node_id: props.nodeId,
      port_id: pinPortId.value,
      value: simulation.value.output ?? null,
    });
    pinMessage.value = 'Pinned';
  } catch (err: any) {
    pinError.value = err?.message || String(err);
  } finally {
    pinning.value = false;
  }
}

function simulationStateClass(status: string): string {
  switch (status) {
    case 'succeeded': return 'bg-green-500/20 text-green-400';
    case 'failed': return 'bg-red-500/20 text-red-400';
    case 'running': return 'bg-blue-500/20 text-blue-400';
    default: return 'bg-slate-700 text-slate-300';
  }
}

// Input mapping: input port id -> "sourceNodeId:sourcePortId"
const inputMappings = ref<Record<string, string>>({});

// Working values for parameter editing
const workingValues = ref<Record<string, unknown>>({});

// Upstream nodes with their blocks (nodes that have edges pointing TO this node)
const upstreamNodes = computed(() => {
  if (!props.nodeId || !graph.value) return [];
  const g = graph.value;
  return g.nodes
    .filter((n) => g.edges.some((e) => e.target === props.nodeId && e.source === n.id))
    .map((n) => {
      const block = blocks.value.find((b) => b.id === n.blockId);
      return { node: n, block };
    })
    .filter((u): u is { node: any; block: BlockDefinition } => u.block !== undefined);
});

watch(
  node,
  (newNode) => {
    if (newNode) {
      workingValues.value = { ...newNode.parameters };
      // Initialize input mappings from node parameters if stored there
      const existing = (newNode.parameters as any)?._inputMappings ?? {};
      inputMappings.value = { ...existing };
      pinPortId.value = newNode.block.outputs[0]?.id ?? '';
    } else {
      workingValues.value = {};
      inputMappings.value = {};
      pinPortId.value = '';
    }
    pinMessage.value = null;
    pinError.value = null;
  }
);

// A new simulation is a new value, so the last pin confirmation no longer applies.
watch(simulation, () => {
  pinMessage.value = null;
  pinError.value = null;
});

function updateParameter(paramId: string, value: unknown) {
  workingValues.value[paramId] = value;
  const n = node.value;
  if (n) {
    store.updateNodeParameters(n.id, { [paramId]: value });
  }
}

function updateInputMapping(inputId: string, value: string) {
  inputMappings.value[inputId] = value || '';
  const n = node.value;
  if (n) {
    const params = { ...n.parameters, _inputMappings: inputMappings.value };
    store.updateNodeParameters(n.id, params);
  }
}

function isSelected(paramId: string, opt: string): boolean {
  const val = workingValues.value[paramId];
  return Array.isArray(val) ? val.includes(opt) : val === opt;
}

function toggleOption(paramId: string, opt: string) {
  const val = workingValues.value[paramId];
  let newVal: unknown;
  if (Array.isArray(val)) {
    if (val.includes(opt)) {
      newVal = val.filter((o: string) => o !== opt);
    } else {
      newVal = [...val, opt];
    }
  } else {
    newVal = opt;
  }
  updateParameter(paramId, newVal);
}

function blockColor(kind: string): string {
  const colors: Record<string, string> = {
    trigger: '#10B981',
    llm: '#3B82F6',
    agent: '#8B5CF6',
    tool: '#F59E0B',
    control: '#EF4444',
    output: '#10B981',
    utility: '#6B7280',
    subgraph: '#A855F7',
  };
  return colors[kind] ?? '#6B7280';
}
</script>

<style scoped>
</style>
