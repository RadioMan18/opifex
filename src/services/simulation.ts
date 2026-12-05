import type {
  AgentGraph,
  BlockDefinition,
  EdgeInstance,
  NodeInstance,
  PortType,
  ValidationError,
} from '@/types/agent';
import {
  isDesktopShell,
  simulateAgentGraph,
  type SimulationBlockDefinition,
  type SimulationGraphPayload,
  type SimulationReport,
  type SimulationValidationIssue,
} from '@/services/ipc';
import type { RunNodeState } from '@/stores/graphStore';

/** What one node did in the last simulation, kept for the node inspector. */
export interface SimulationNodeResult {
  status: RunNodeState;
  output: unknown;
  error: string | null;
  tokensIn: number | null;
  tokensOut: number | null;
}

export interface SimulationPayload {
  graph: SimulationGraphPayload;
  definitions: SimulationBlockDefinition[];
}

export interface SimulationOutcome {
  /**
   * The validator's verdict for the graph, independent of what the run did
   * afterwards: a node failing does not make a valid graph invalid.
   */
  validationValid: boolean;
  /** True when validation refused the graph, so no node was executed. */
  blocked: boolean;
  runStatus: 'succeeded' | 'failed' | 'cancelled';
  nodeStates: Record<string, RunNodeState>;
  edgeStates: Record<string, RunNodeState>;
  nodeResults: Record<string, SimulationNodeResult>;
  validationIssues: ValidationError[];
  summary: string;
}

// The Rust enums are PascalCase (`BlockKind::LLM`), the canvas is kebab-case.
const BLOCK_KINDS: Record<BlockDefinition['kind'], string> = {
  trigger: 'Trigger',
  llm: 'LLM',
  agent: 'Agent',
  tool: 'Tool',
  control: 'Control',
  output: 'Output',
  utility: 'Utility',
  subgraph: 'Subgraph',
};

const PORT_TYPES: Record<PortType, string> = {
  string: 'String',
  number: 'Number',
  boolean: 'Boolean',
  object: 'Object',
  any: 'Any',
  message: 'Message',
  llm: 'LLM',
  tool: 'Tool',
  json: 'Json',
};

const PARAMETER_TYPES: Record<BlockDefinition['parameters'][number]['type'], string> = {
  string: 'String',
  number: 'Number',
  boolean: 'Boolean',
  select: 'Select',
  'multi-select': 'MultiSelect',
  textarea: 'Textarea',
  code: 'Code',
  credential: 'Credential',
};

/**
 * Build the engine payload from the canvas.
 *
 * Edges on the canvas are node-to-node, while the engine and validator speak in
 * port handles. A handle is taken from the inspector's input mapping when one
 * exists, otherwise from the block's first output and first input port, which is
 * the pair the canvas draws.
 *
 * Disabled nodes are left out of the payload: disabling a block means "do not
 * run this", and the engine has no field for it.
 */
export function buildSimulationPayload(
  graph: AgentGraph,
  blocks: BlockDefinition[],
  disabled: string[] = []
): SimulationPayload {
  const excluded = new Set(disabled);
  const nodes = graph.nodes.filter((node) => !excluded.has(node.id));
  const included = new Set(nodes.map((node) => node.id));
  const blockById = new Map(blocks.map((block) => [block.id, block]));
  const nodeById = new Map(graph.nodes.map((node) => [node.id, node]));

  const edges = graph.edges
    .filter((edge) => included.has(edge.source) && included.has(edge.target))
    .map((edge) => {
      const { sourceHandle, targetHandle } = edgeHandles(edge, nodeById, blockById);
      return {
        id: edge.id,
        source: edge.source,
        source_handle: sourceHandle,
        target: edge.target,
        target_handle: targetHandle,
      };
    });

  const definitions: SimulationBlockDefinition[] = [];
  const seen = new Set<string>();
  for (const node of nodes) {
    const block = blockById.get(node.blockId);
    if (!block) continue;
    const key = `${block.id}@${block.version}`;
    if (seen.has(key)) continue;
    seen.add(key);
    definitions.push(toEngineDefinition(block));
  }

  return {
    graph: {
      id: graph.id,
      name: graph.name,
      description: graph.description ?? null,
      schema_version: graph.schemaVersion,
      nodes: nodes.map((node) => ({
        id: node.id,
        block_id: node.blockId,
        block_version: node.blockVersion,
        position: { x: node.position.x, y: node.position.y },
        parameters: node.parameters,
        sub_graph: null,
        is_collapsed: node.isCollapsed,
      })),
      edges,
      viewport: null,
      metadata: null,
    },
    definitions,
  };
}

function edgeHandles(
  edge: EdgeInstance,
  nodeById: Map<string, NodeInstance>,
  blockById: Map<string, BlockDefinition>
): { sourceHandle: string; targetHandle: string } {
  const sourceBlock = blockById.get(nodeById.get(edge.source)?.blockId ?? '');
  const targetNode = nodeById.get(edge.target);
  const targetBlock = blockById.get(targetNode?.blockId ?? '');

  const mappings = (targetNode?.parameters?._inputMappings ?? {}) as Record<string, string>;
  const mapped = Object.entries(mappings).find(([, value]) => value.startsWith(`${edge.source}:`));

  // A required input is the one a connection is expected to feed, so it is the
  // better guess than whichever port happens to come first.
  const defaultInput = targetBlock?.inputs.find((port) => port.required) ?? targetBlock?.inputs[0];

  const sourceHandle = mapped ? mapped[1].slice(edge.source.length + 1) : sourceBlock?.outputs[0]?.id;
  const targetHandle = mapped ? mapped[0] : defaultInput?.id;

  return {
    sourceHandle: sourceHandle ?? 'output',
    targetHandle: targetHandle ?? 'input',
  };
}

function toEngineDefinition(block: BlockDefinition): SimulationBlockDefinition {
  return {
    id: block.id,
    version: block.version,
    name: block.name,
    description: block.description ?? null,
    category: block.category,
    kind: BLOCK_KINDS[block.kind] ?? 'Utility',
    origin: block.origin === 'imported' ? 'Imported' : 'User',
    inputs: block.inputs.map((port) => ({
      id: port.id,
      name: port.name,
      type: PORT_TYPES[port.type] ?? 'Any',
      direction: 'Input',
      required: port.required,
      default_value: port.defaultValue ?? null,
    })),
    outputs: block.outputs.map((port) => ({
      id: port.id,
      name: port.name,
      type: PORT_TYPES[port.type] ?? 'Any',
      direction: 'Output',
      required: port.required,
      default_value: port.defaultValue ?? null,
    })),
    parameters: block.parameters.map((parameter) => ({
      id: parameter.id,
      name: parameter.name,
      param_type: PARAMETER_TYPES[parameter.type] ?? 'String',
      label: parameter.label,
      required: parameter.required,
      default_value: parameter.defaultValue ?? null,
      options: parameter.options ?? null,
      sensitive: parameter.sensitive,
    })),
    spec_json: block.specJson ?? {},
  };
}

/** Turn the engine's report into what the canvas and inspector paint. */
export function paintSimulation(
  report: SimulationReport,
  graph: AgentGraph,
  options: { disabled?: string[]; blocks?: BlockDefinition[] } = {}
): SimulationOutcome {
  const disabled = new Set(options.disabled ?? []);
  const blockById = new Map((options.blocks ?? []).map((block) => [block.id, block]));
  const validationIssues = report.validation.errors.map(toValidationIssue);
  const validationValid = report.validation.valid;
  const nodeStates: Record<string, RunNodeState> = {};
  const nodeResults: Record<string, SimulationNodeResult> = {};

  const allEdgesSkipped = (): Record<string, RunNodeState> => {
    const edgeStates: Record<string, RunNodeState> = {};
    for (const edge of graph.edges) edgeStates[edge.id] = 'skipped';
    return edgeStates;
  };

  if (!report.validation.valid || !report.run) {
    for (const node of graph.nodes) nodeStates[node.id] = 'skipped';
    const errorCount = validationIssues.filter((issue) => issue.severity === 'error').length;
    return {
      validationValid,
      blocked: true,
      runStatus: 'failed',
      nodeStates,
      edgeStates: allEdgesSkipped(),
      nodeResults,
      validationIssues,
      summary: errorCount
        ? `Blocked by ${errorCount} validation error${errorCount === 1 ? '' : 's'}`
        : 'Nothing was executed',
    };
  }

  for (const row of report.nodes) {
    const status = nodeStateFromEngine(row.status);
    nodeStates[row.node_path] = status;
    nodeResults[row.node_path] = {
      status,
      output: row.output_json ?? null,
      error: errorText(row.error_json),
      tokensIn: row.tokens_in,
      tokensOut: row.tokens_out,
    };
  }

  // Nodes the engine never reached (the run stopped early) and blocks held back
  // by the canvas read as skipped rather than as untouched.
  for (const node of graph.nodes) {
    if (!nodeStates[node.id]) nodeStates[node.id] = 'skipped';
    if (disabled.has(node.id)) nodeStates[node.id] = 'skipped';
  }

  const edgeStates: Record<string, RunNodeState> = {};
  for (const edge of graph.edges) {
    const source = nodeStates[edge.source];
    const target = nodeStates[edge.target];
    // A wire fails where the run broke: the edge feeding the failed node. Edges
    // downstream of it never carried data, so they read as skipped.
    edgeStates[edge.id] =
      target === 'failed'
        ? 'failed'
        : source === 'succeeded' && target === 'succeeded'
          ? 'succeeded'
          : 'skipped';
  }

  const runStatus = runStatusFromEngine(report.run.status);
  const succeeded = Object.values(nodeStates).filter((state) => state === 'succeeded').length;
  const failedRow = report.nodes.find((row) => nodeStateFromEngine(row.status) === 'failed');
  const failureNode = failedRow
    ? graph.nodes.find((node) => node.id === failedRow.node_path)
    : undefined;
  const failureName =
    (failureNode && blockById.get(failureNode.blockId)?.name) ?? failedRow?.node_path ?? 'a block';

  const summary =
    runStatus === 'succeeded'
      ? `${succeeded} of ${graph.nodes.length} node${graph.nodes.length === 1 ? '' : 's'} simulated`
      : runStatus === 'cancelled'
        ? 'Run cancelled'
        : failedRow
          ? `Failed at ${failureName}: ${errorText(failedRow.error_json) ?? 'no reason given'}`
          : 'Run failed';

  return {
    validationValid,
    blocked: false,
    runStatus,
    nodeStates,
    edgeStates,
    nodeResults,
    validationIssues,
    summary,
  };
}

/**
 * Simulate the canvas graph. The graph is sent as-is because it is session-only;
 * nothing is written to the database.
 */
export async function runSimulation(
  graph: AgentGraph,
  blocks: BlockDefinition[],
  disabled: string[] = []
): Promise<SimulationOutcome> {
  if (!isDesktopShell()) {
    throw new Error(
      'Simulation needs the desktop app — the Rust execution engine is not available in a browser tab.'
    );
  }
  const payload = buildSimulationPayload(graph, blocks, disabled);
  const report = await simulateAgentGraph({
    graph: payload.graph,
    definitions: payload.definitions,
    mode: 'Mock',
  });
  return paintSimulation(report, graph, { disabled, blocks });
}

function toValidationIssue(issue: SimulationValidationIssue): ValidationError {
  return {
    severity: issue.severity === 'Error' ? 'error' : 'warning',
    code: issue.code,
    message: issue.message,
    suggestion: issue.suggestion ?? undefined,
    nodePath: issue.node_path ?? undefined,
    portId: issue.port_id ?? undefined,
    edgeId: issue.edge_id ?? undefined,
  };
}

function nodeStateFromEngine(status: string): RunNodeState {
  switch (status) {
    case 'Succeeded':
      return 'succeeded';
    case 'Failed':
      return 'failed';
    case 'Running':
      return 'running';
    default:
      // Queued, Skipped and Cancelled never executed in this run.
      return 'skipped';
  }
}

function runStatusFromEngine(status: string): 'succeeded' | 'failed' | 'cancelled' {
  switch (status) {
    case 'Succeeded':
      return 'succeeded';
    case 'Cancelled':
      return 'cancelled';
    default:
      return 'failed';
  }
}

function errorText(error: unknown): string | null {
  if (error === null || error === undefined) return null;
  if (typeof error === 'string') return error;
  if (typeof error === 'object' && 'message' in (error as Record<string, unknown>)) {
    return String((error as Record<string, unknown>).message);
  }
  return JSON.stringify(error);
}
