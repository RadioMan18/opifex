import { describe, expect, it } from 'vitest';
import type { AgentGraph, BlockDefinition } from '@/types/agent';
import type { SimulationReport } from '@/services/ipc';
import { buildSimulationPayload, paintSimulation } from '@/services/simulation';

const blocks: BlockDefinition[] = [
  {
    id: 'builtin:input',
    version: 1,
    name: 'Entry Point',
    description: undefined,
    category: 'Triggers',
    kind: 'trigger',
    origin: 'user',
    inputs: [],
    outputs: [{ id: 'message', name: 'Message', type: 'string', direction: 'output', required: false }],
    parameters: [],
    specJson: {},
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
  },
  {
    id: 'builtin:llm-prompt',
    version: 1,
    name: 'Prompt Weaver',
    description: undefined,
    category: 'LLM',
    kind: 'llm',
    origin: 'user',
    inputs: [
      { id: 'system', name: 'System', type: 'string', direction: 'input', required: false },
      { id: 'message', name: 'Message', type: 'string', direction: 'input', required: true },
    ],
    outputs: [{ id: 'completion', name: 'Completion', type: 'string', direction: 'output', required: false }],
    parameters: [
      {
        id: 'model',
        name: 'model',
        type: 'string',
        label: 'Model',
        required: false,
        defaultValue: 'llama3.2',
        sensitive: false,
      },
    ],
    specJson: {},
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
  },
];

function canvas(): AgentGraph {
  return {
    id: 'graph-1',
    name: 'Canvas',
    schemaVersion: 1,
    nodes: [
      {
        id: 'n1',
        blockId: 'builtin:input',
        blockVersion: 1,
        position: { x: 0, y: 0 },
        parameters: {},
        isCollapsed: false,
      },
      {
        id: 'n2',
        blockId: 'builtin:llm-prompt',
        blockVersion: 1,
        position: { x: 200, y: 0 },
        parameters: {},
        isCollapsed: false,
      },
      {
        id: 'n3',
        blockId: 'builtin:llm-prompt',
        blockVersion: 1,
        position: { x: 400, y: 0 },
        // The inspector's input mapping names the port an edge feeds.
        parameters: { _inputMappings: { system: 'n2:completion' } },
        isCollapsed: false,
      },
    ],
    edges: [
      { id: 'e1', source: 'n1', target: 'n2' },
      { id: 'e2', source: 'n2', target: 'n3' },
    ],
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
  };
}

function nodeRow(nodeId: string, status: string, output: unknown = null, error: unknown = null) {
  return {
    id: `run-${nodeId}`,
    run_id: 'run-1',
    parent_node_run_id: null,
    node_path: nodeId,
    attempt: 1,
    status,
    input_json: null,
    output_json: output,
    error_json: error,
    truncated: false,
    tokens_in: null,
    tokens_out: null,
    started_at: '2026-01-01T00:00:00Z',
    ended_at: '2026-01-01T00:00:00Z',
  };
}

function report(overrides: Partial<SimulationReport> = {}): SimulationReport {
  return {
    validation: { valid: true, errors: [], graph_hash: 'hash' },
    run: {
      id: 'run-1',
      graph_id: 'graph-1',
      graph_hash: 'hash',
      mode: 'Mock',
      scope_json: {},
      trigger_json: null,
      status: 'Succeeded',
      error_json: null,
      started_at: '2026-01-01T00:00:00Z',
      ended_at: '2026-01-01T00:00:01Z',
    },
    nodes: [
      nodeRow('n1', 'Succeeded', { message: 'hello' }),
      nodeRow('n2', 'Succeeded', { completion: 'LLM response placeholder' }),
      nodeRow('n3', 'Succeeded', { completion: 'LLM response placeholder' }),
    ],
    ...overrides,
  };
}

describe('buildSimulationPayload', () => {
  it('converts the canvas graph to the engine shape', () => {
    const payload = buildSimulationPayload(canvas(), blocks);

    expect(payload.graph.schema_version).toBe(1);
    expect(payload.graph.nodes[0]).toMatchObject({
      id: 'n1',
      block_id: 'builtin:input',
      block_version: 1,
      is_collapsed: false,
      sub_graph: null,
    });
    expect(payload.graph.edges).toHaveLength(2);
  });

  it('uses real port handles, preferring a required input', () => {
    const payload = buildSimulationPayload(canvas(), blocks);

    // No mapping on n2, so the edge feeds its required `message` input.
    expect(payload.graph.edges[0]).toEqual({
      id: 'e1',
      source: 'n1',
      source_handle: 'message',
      target: 'n2',
      target_handle: 'message',
    });
    // n3 maps its `system` input to n2's completion port.
    expect(payload.graph.edges[1]).toEqual({
      id: 'e2',
      source: 'n2',
      source_handle: 'completion',
      target: 'n3',
      target_handle: 'system',
    });
  });

  it('sends definitions in the engine enum shape', () => {
    const payload = buildSimulationPayload(canvas(), blocks);
    const prompt = payload.definitions.find((definition) => definition.id === 'builtin:llm-prompt');

    expect(prompt?.kind).toBe('LLM');
    expect(prompt?.origin).toBe('User');
    expect(prompt?.inputs[0]).toMatchObject({ id: 'system', type: 'String', direction: 'Input' });
    expect(prompt?.parameters[0]).toMatchObject({ id: 'model', param_type: 'String' });
    // One definition per block, even though two nodes use the prompt block.
    expect(blocks).toHaveLength(2);
    expect(payload.definitions).toHaveLength(2);
  });

  it('leaves disabled blocks and their edges out of the run', () => {
    const payload = buildSimulationPayload(canvas(), blocks, ['n2']);

    expect(payload.graph.nodes.map((node) => node.id)).toEqual(['n1', 'n3']);
    // e1 and e2 both touch n2, so nothing connects the remaining nodes.
    expect(payload.graph.edges).toHaveLength(0);
  });
});

describe('paintSimulation', () => {
  it('paints statuses from the engine as they came back', () => {
    const graph = canvas();
    const outcome = paintSimulation(report(), graph, { blocks });

    expect(outcome.blocked).toBe(false);
    expect(outcome.validationValid).toBe(true);
    expect(outcome.runStatus).toBe('succeeded');
    expect(outcome.nodeStates).toEqual({ n1: 'succeeded', n2: 'succeeded', n3: 'succeeded' });
    expect(outcome.edgeStates).toEqual({ e1: 'succeeded', e2: 'succeeded' });
    expect(outcome.nodeResults.n2.output).toEqual({ completion: 'LLM response placeholder' });
    expect(outcome.summary).toBe('3 of 3 nodes simulated');
  });

  it('marks blocks the canvas disabled as skipped', () => {
    const graph = canvas();
    const outcome = paintSimulation(report(), graph, { blocks, disabled: ['n3'] });

    expect(outcome.nodeStates.n3).toBe('skipped');
    expect(outcome.edgeStates.e2).toBe('skipped');
  });

  it('reports a blocked graph without pretending anything ran', () => {
    const graph = canvas();
    const outcome = paintSimulation(
      report({
        validation: {
          valid: false,
          errors: [
            {
              severity: 'Error',
              code: 'NO_TRIGGER',
              message: 'Graph lacks an Input block.',
              suggestion: 'Drag an Input block onto the canvas.',
              node_path: null,
              port_id: null,
              edge_id: null,
            },
          ],
          graph_hash: 'hash',
        },
        run: null,
        nodes: [],
      }),
      graph,
      { blocks }
    );

    expect(outcome.blocked).toBe(true);
    expect(outcome.validationValid).toBe(false);
    expect(outcome.runStatus).toBe('failed');
    expect(Object.values(outcome.nodeStates)).toEqual(['skipped', 'skipped', 'skipped']);
    expect(outcome.validationIssues[0]).toMatchObject({
      severity: 'error',
      code: 'NO_TRIGGER',
      suggestion: 'Drag an Input block onto the canvas.',
    });
    expect(outcome.summary).toBe('Blocked by 1 validation error');
  });

  it('stops at the failed node and names the block', () => {
    const graph = canvas();
    const failed = report({
      run: {
        id: 'run-1',
        graph_id: 'graph-1',
        graph_hash: 'hash',
        mode: 'Mock',
        scope_json: {},
        trigger_json: null,
        status: 'Failed',
        error_json: 'Execution stopped at node n2: Unknown block type',
        started_at: '2026-01-01T00:00:00Z',
        ended_at: '2026-01-01T00:00:01Z',
      },
      nodes: [
        nodeRow('n1', 'Succeeded', { message: 'hello' }),
        nodeRow('n2', 'Failed', null, { message: 'Unknown block type' }),
        nodeRow('n3', 'Queued'),
      ],
    });

    const outcome = paintSimulation(failed, graph, { blocks });

    // A node failure is a run outcome, not a verdict on the graph.
    expect(outcome.validationValid).toBe(true);
    expect(outcome.blocked).toBe(false);
    expect(outcome.nodeStates).toEqual({ n1: 'succeeded', n2: 'failed', n3: 'skipped' });
    expect(outcome.edgeStates).toEqual({ e1: 'failed', e2: 'skipped' });
    expect(outcome.nodeResults.n2.error).toBe('Unknown block type');
    expect(outcome.summary).toBe('Failed at Prompt Weaver: Unknown block type');
  });
});
