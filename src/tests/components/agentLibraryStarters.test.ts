import { describe, it, expect, vi } from 'vitest';
import { mount } from '@vue/test-utils';
import AgentLibrary from '@/components/AgentLibrary.vue';
import type { AgentListItem } from '@/types/agent';

function starter(index: number): AgentListItem {
  return {
    id: `starter-${index}`,
    name: ['Support Triage', 'Research Scout', 'RAG Knowledge', 'Code Reviewer', 'Content Writer'][index]!,
    description: `Starter ${index}`,
    model: 'llama3.2',
    isStarter: true,
    updatedAt: '2024-01-01T00:00:00Z',
  };
}

function userAgent(index: number): AgentListItem {
  return {
    id: `agent-${index}`,
    name: `My Agent ${index}`,
    description: null,
    model: 'llama3.2',
    isStarter: false,
    updatedAt: '2024-01-02T00:00:00Z',
  };
}

function mountLibrary(agents: AgentListItem[]) {
  const onSelect = vi.fn();
  const onDuplicate = vi.fn();
  const onExport = vi.fn();
  const onDelete = vi.fn();
  const wrapper = mount(AgentLibrary, {
    props: {
      agents,
      onSelect,
      onCreate: vi.fn(),
      onRename: vi.fn(),
      onDuplicate,
      onExport,
      onDelete,
    },
  });
  return { wrapper, onSelect, onDuplicate, onExport, onDelete };
}

// The marketplace section has its own heading; these assertions are about agents.
const headings = (wrapper: ReturnType<typeof mountLibrary>['wrapper']) =>
  wrapper.findAll('.library-section:not(.marketplace-section) h4').map(h => h.text());

describe('AgentLibrary starter section', () => {
  // The Rust seed test proves the rows exist; this proves the library the user
  // sees puts all five under Starters and nothing under Your Agents.
  it('lists the seeded starters under Starters with no Your Agents section', () => {
    const { wrapper } = mountLibrary([0, 1, 2, 3, 4].map(starter));

    expect(headings(wrapper)).toContain('Starter Agents');
    expect(headings(wrapper)).not.toContain('Your Agents');
    expect(wrapper.findAll('.agent-item')).toHaveLength(5);
    expect(wrapper.findAll('.agent-badge').map(b => b.text())).toEqual(Array(5).fill('Starter'));
    expect(wrapper.findAll('[title="Clone starter"]')).toHaveLength(5);
  });

  it('keeps user agents in their own section and leaves starters read-only', () => {
    const { wrapper } = mountLibrary([0, 1, 2, 3, 4].map(starter).concat([userAgent(1)]));

    expect(headings(wrapper)).toEqual(['Starter Agents', 'Your Agents']);
    expect(wrapper.findAll('.agent-item')).toHaveLength(6);
    // Only the user row carries the full row actions; a starter is cloned, not deleted.
    expect(wrapper.findAll('[title="Export"]')).toHaveLength(1);
    expect(wrapper.findAll('[title="Delete"]')).toHaveLength(1);
    expect(wrapper.findAll('[title="Clone starter"]')).toHaveLength(5);
  });

  it('selects a starter on click and clones it without selecting twice', async () => {
    const { wrapper, onSelect, onDuplicate } = mountLibrary([0, 1, 2, 3, 4].map(starter));

    await wrapper.findAll('.agent-item')[0]!.trigger('click');
    expect(onSelect).toHaveBeenCalledWith('starter-0');

    await wrapper.findAll('[title="Clone starter"]')[0]!.trigger('click');
    expect(onDuplicate).toHaveBeenCalledWith('starter-0');
    expect(onSelect).toHaveBeenCalledTimes(1);
  });
});
