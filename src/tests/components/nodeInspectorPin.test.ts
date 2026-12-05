import { describe, it, expect, vi, beforeEach } from 'vitest';
import { mount, flushPromises } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import NodeInspector from '@/components/NodeInspector.vue';
import { useGraphStore } from '@/stores/graphStore';
import { pinAgentData } from '@/services/ipc';
import type { BlockDefinition } from '@/types/agent';

vi.mock('@/services/ipc');

const mockPinAgentData = vi.mocked(pinAgentData);

const block: BlockDefinition = {
  id: 'builtin:llm-prompt',
  version: 1,
  name: 'Prompt Weaver',
  description: 'Send a message to the LLM provider and return completion.',
  category: 'LLM',
  kind: 'llm',
  origin: 'user',
  inputs: [{ id: 'message', name: 'Message', type: 'string', direction: 'input', required: true }],
  outputs: [
    { id: 'completion', name: 'Completion', type: 'string', direction: 'output', required: false },
    { id: 'trace', name: 'Trace', type: 'json', direction: 'output', required: false },
  ],
  parameters: [],
  specJson: {},
  createdAt: '2024-01-01T00:00:00Z',
  updatedAt: '2024-01-01T00:00:00Z',
};

let nodeId: string;

function setUpRun(output: unknown) {
  const store = useGraphStore();
  store.setGraph({
    id: 'graph-1',
    name: 'Test Graph',
    description: undefined,
    schemaVersion: 1,
    nodes: [],
    edges: [],
    createdAt: '2024-01-01T00:00:00Z',
    updatedAt: '2024-01-01T00:00:00Z',
  });
  store.blocks = [block];
  nodeId = store.addNode({
    blockId: block.id,
    blockVersion: 1,
    position: { x: 0, y: 0 },
    parameters: {},
    subGraph: undefined,
    isCollapsed: false,
  })!;
  store.setRunVisual(
    { [nodeId]: 'succeeded' },
    {},
    'Run finished',
    {
      [nodeId]: {
        status: 'succeeded',
        output,
        error: null,
        tokensIn: null,
        tokensOut: null,
      },
    }
  );
}

describe('NodeInspector pin output', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    setActivePinia(createPinia());
    mockPinAgentData.mockResolvedValue(undefined);
  });

  it('pins the simulated value to the block\'s output port', async () => {
    setUpRun({ answer: 42 });
    const wrapper = mount(NodeInspector, {
      props: { nodeId, agentId: 'agent-1' },
    });

    expect(wrapper.text()).toContain('Last simulation');
    await wrapper.find('.pin-output').trigger('click');
    await flushPromises();

    expect(mockPinAgentData).toHaveBeenCalledWith({
      agent_id: 'agent-1',
      node_id: nodeId,
      port_id: 'completion',
      value: { answer: 42 },
    });
    expect(wrapper.text()).toContain('Pinned');
  });

  it('pins against the port chosen in the select', async () => {
    setUpRun('all done');
    const wrapper = mount(NodeInspector, {
      props: { nodeId, agentId: 'agent-1' },
    });

    await wrapper.find('select').setValue('trace');
    await wrapper.find('.pin-output').trigger('click');
    await flushPromises();

    expect(mockPinAgentData).toHaveBeenCalledWith({
      agent_id: 'agent-1',
      node_id: nodeId,
      port_id: 'trace',
      value: 'all done',
    });
  });

  it('cannot pin while no agent is open', async () => {
    setUpRun({ answer: 42 });
    const wrapper = mount(NodeInspector, { props: { nodeId } });

    const button = wrapper.find('.pin-output');
    expect(button.attributes('disabled')).toBeDefined();

    await button.trigger('click');
    await flushPromises();
    expect(mockPinAgentData).not.toHaveBeenCalled();
  });

  it('reports a failed pin next to the button', async () => {
    setUpRun({ answer: 42 });
    mockPinAgentData.mockRejectedValue(new Error('database is locked'));
    const wrapper = mount(NodeInspector, {
      props: { nodeId, agentId: 'agent-1' },
    });

    await wrapper.find('.pin-output').trigger('click');
    await flushPromises();

    expect(wrapper.text()).toContain('database is locked');
    expect(wrapper.text()).not.toContain('Pinned');
  });
});
