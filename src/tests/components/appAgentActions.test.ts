import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils';
import { setActivePinia, createPinia } from 'pinia';
import App from '@/App.vue';
import AgentLibrary from '@/components/AgentLibrary.vue';
import PlanPane from '@/components/PlanPane.vue';
import { useAgentStore } from '@/stores/agentStore';
import {
  duplicateAgent,
  exportAgent,
  getAgent,
  importAgent,
  isDesktopShell,
  listAgents,
  listConversations,
  listPlanVersions,
  loadMessages,
  renameAgent,
  savePlanVersion,
  writeFile,
} from '@/services/ipc';
import type { Agent, AgentListItem, AgentPlan } from '@/types/agent';

vi.mock('@/services/ipc');

const { mockOpenDialog, mockSaveDialog, mockReadFile } = vi.hoisted(() => ({
  mockOpenDialog: vi.fn(),
  mockSaveDialog: vi.fn(),
  mockReadFile: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({ open: mockOpenDialog, save: mockSaveDialog }));
vi.mock('@tauri-apps/plugin-fs', () => ({ readFile: mockReadFile }));

const mockDuplicateAgent = vi.mocked(duplicateAgent);
const mockExportAgent = vi.mocked(exportAgent);
const mockGetAgent = vi.mocked(getAgent);
const mockImportAgent = vi.mocked(importAgent);
const mockIsDesktopShell = vi.mocked(isDesktopShell);
const mockListAgents = vi.mocked(listAgents);
const mockListConversations = vi.mocked(listConversations);
const mockListPlanVersions = vi.mocked(listPlanVersions);
const mockLoadMessages = vi.mocked(loadMessages);
const mockRenameAgent = vi.mocked(renameAgent);
const mockSavePlanVersion = vi.mocked(savePlanVersion);
const mockWriteFile = vi.mocked(writeFile);

const plan: AgentPlan = {
  goal: 'Triage tickets by urgency',
  steps: [],
  tools: [],
  knowledgeSources: [],
  triggers: [],
  outputs: [],
};

const agentRow: AgentListItem = {
  id: 'agent-1',
  name: 'Support Triage',
  description: 'Triages support tickets',
  model: 'ollama',
  isStarter: false,
  updatedAt: '2024-01-01T00:00:00Z',
};

const agent: Agent = {
  ...agentRow,
  specJson: plan,
  createdAt: '2024-01-01T00:00:00Z',
};

const savedVersion = {
  id: 'version-1',
  agentId: 'agent-1',
  label: null,
  specJson: plan,
  createdAt: '2024-01-02T00:00:00Z',
};

const jsonBytes = (text: string) => new TextEncoder().encode(text);

let wrapper: VueWrapper | null = null;

function mountApp(): VueWrapper {
  // The canvas needs Vue Flow's measuring layer; every case here drives the
  // Oppy workspace and the dialogs, so the canvas is the one stub.
  wrapper = mount(App, {
    attachTo: document.body,
    global: { stubs: { AgentCanvas: true } },
  });
  return wrapper;
}

async function switchToOppy(app: VueWrapper) {
  await app.find('button[title="Oppy chat mode"]').trigger('click');
  await flushPromises();
}

async function openImportDialog(app: VueWrapper) {
  await app.find('button[title="More actions"]').trigger('click');
  const entry = app
    .findAll('.utility-menu-item')
    .find(button => button.text().includes('Import Agent'));
  expect(entry, 'the utility menu offers Import Agent').toBeTruthy();
  await entry!.trigger('click');
  await flushPromises();
}

function errorBanner(app: VueWrapper): string {
  const banner = app.find('.error-banner');
  return banner.exists() ? banner.text() : '';
}

describe('App agent actions', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    setActivePinia(createPinia());

    // A browser tab has no backend: this keeps App's onMounted startup calls
    // out of the way so each case drives one action.
    mockIsDesktopShell.mockReturnValue(false);
    mockListAgents.mockResolvedValue([]);
    mockGetAgent.mockResolvedValue(agent);
    mockListConversations.mockResolvedValue([]);
    mockLoadMessages.mockResolvedValue([]);
    mockListPlanVersions.mockResolvedValue([]);
    mockWriteFile.mockResolvedValue(undefined);

    const store = useAgentStore();
    store.state.agents = [agentRow];
    store.state.currentAgent = null;
    store.state.currentPlan = null;
    store.state.error = null;
    store.state.messages = [];
    store.state.conversations = [];
    store.state.currentConversationId = null;
    store.state.planVersions = [];
    store.state.loading = false;
    store.state.streaming = false;
    store.state.streamingMsgId = null;
  });

  afterEach(() => {
    wrapper?.unmount();
    wrapper = null;
    document.body.innerHTML = '';
  });

  describe('rename', () => {
    it('renames the row the library asked for and closes the dialog', async () => {
      mockRenameAgent.mockResolvedValue({ ...agent, name: 'Escalations' });
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('rename', 'agent-1');
      await flushPromises();

      expect(app.find('.modal h3').text()).toBe('Rename Agent');
      await app.find('.modal .form-input').setValue('  Escalations  ');
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockRenameAgent).toHaveBeenCalledWith('agent-1', 'Escalations');
      expect(app.find('.modal').exists()).toBe(false);
    });

    it('refuses a blank name without calling the backend', async () => {
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('rename', 'agent-1');
      await flushPromises();
      await app.find('.modal .form-input').setValue('   ');
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockRenameAgent).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('Agent name must not be empty');
      expect(app.find('.modal').exists()).toBe(true);
    });

    it('keeps the dialog open when the backend refuses the name', async () => {
      mockRenameAgent.mockRejectedValue(new Error('Agent not found: agent-1'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('rename', 'agent-1');
      await flushPromises();
      await app.find('.modal .form-input').setValue('Escalations');
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockRenameAgent).toHaveBeenCalledWith('agent-1', 'Escalations');
      expect(errorBanner(app)).toContain('Agent not found: agent-1');
      expect(app.find('.modal').exists()).toBe(true);
    });
  });

  describe('duplicate', () => {
    it('offers a copy name, then duplicates with it', async () => {
      mockDuplicateAgent.mockResolvedValue({ ...agent, id: 'agent-1-copy' });
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('duplicate', 'agent-1');
      await flushPromises();

      expect(app.find('.modal h3').text()).toBe('Duplicate Agent');
      expect((app.find('.modal .form-input').element as HTMLInputElement).value).toBe(
        'Support Triage copy'
      );
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockDuplicateAgent).toHaveBeenCalledWith('agent-1', 'Support Triage copy');
      expect(app.find('.modal').exists()).toBe(false);
    });

    it('refuses a blank copy name without calling the backend', async () => {
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('duplicate', 'agent-1');
      await flushPromises();
      await app.find('.modal .form-input').setValue('  ');
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockDuplicateAgent).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('Agent name must not be empty');
      expect(app.find('.modal').exists()).toBe(true);
    });

    it('keeps the dialog open when the copy cannot be made', async () => {
      mockDuplicateAgent.mockRejectedValue(new Error('Agent not found: agent-1'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('duplicate', 'agent-1');
      await flushPromises();
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(errorBanner(app)).toContain('Agent not found: agent-1');
      expect(app.find('.modal').exists()).toBe(true);
    });
  });

  describe('export', () => {
    it('writes the document the backend returned to the chosen file', async () => {
      mockExportAgent.mockResolvedValue('{"name":"Support Triage"}');
      mockSaveDialog.mockResolvedValue('C:/tmp/Support Triage.json');
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('export', 'agent-1');
      await flushPromises();

      expect(mockExportAgent).toHaveBeenCalledWith('agent-1');
      expect(mockSaveDialog).toHaveBeenCalledWith(
        expect.objectContaining({ defaultPath: 'Support Triage.json' })
      );
      expect(mockWriteFile).toHaveBeenCalledWith(
        'C:/tmp/Support Triage.json',
        '{"name":"Support Triage"}'
      );
      expect(errorBanner(app)).toBe('');
    });

    it('writes nothing when the save dialog is cancelled', async () => {
      mockExportAgent.mockResolvedValue('{"name":"Support Triage"}');
      mockSaveDialog.mockResolvedValue(null);
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('export', 'agent-1');
      await flushPromises();

      expect(mockSaveDialog).toHaveBeenCalled();
      expect(mockWriteFile).not.toHaveBeenCalled();
    });

    it('reports a failed export and never offers a file', async () => {
      mockExportAgent.mockRejectedValue(new Error('Agent not found: agent-1'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('export', 'agent-1');
      await flushPromises();

      expect(mockSaveDialog).not.toHaveBeenCalled();
      expect(mockWriteFile).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('Agent not found: agent-1');
    });

    it('reports a file that cannot be written', async () => {
      mockExportAgent.mockResolvedValue('{"name":"Support Triage"}');
      mockSaveDialog.mockResolvedValue('C:/readonly/agent.json');
      mockWriteFile.mockRejectedValue(new Error('Access is denied'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('export', 'agent-1');
      await flushPromises();

      expect(errorBanner(app)).toContain('Access is denied');
    });
  });

  describe('import', () => {
    it('imports the single path the dialog answers with, then opens the agent', async () => {
      mockOpenDialog.mockResolvedValue('C:/tmp/support.json');
      mockReadFile.mockResolvedValue(jsonBytes('{"name":"Support Triage"}'));
      mockImportAgent.mockResolvedValue(agent);
      const app = mountApp();
      await switchToOppy(app);
      await openImportDialog(app);

      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockReadFile).toHaveBeenCalledWith('C:/tmp/support.json');
      expect(mockImportAgent).toHaveBeenCalledWith('{"name":"Support Triage"}');
      expect(mockGetAgent).toHaveBeenCalledWith('agent-1');
      expect(app.find('.modal').exists()).toBe(false);
    });

    it('does nothing when the file dialog is cancelled', async () => {
      mockOpenDialog.mockResolvedValue(null);
      const app = mountApp();
      await switchToOppy(app);
      await openImportDialog(app);

      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockReadFile).not.toHaveBeenCalled();
      expect(mockImportAgent).not.toHaveBeenCalled();
      expect(app.find('.modal').exists()).toBe(true);
    });

    it('reports an unreadable file and keeps the dialog open', async () => {
      mockOpenDialog.mockResolvedValue('C:/tmp/support.json');
      mockReadFile.mockRejectedValue(new Error('File not found'));
      const app = mountApp();
      await switchToOppy(app);
      await openImportDialog(app);

      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockImportAgent).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('File not found');
      expect(app.find('.modal').exists()).toBe(true);
    });

    it('keeps the dialog open when the document is refused', async () => {
      mockOpenDialog.mockResolvedValue('C:/tmp/broken.json');
      mockReadFile.mockResolvedValue(jsonBytes('{"name":'));
      mockImportAgent.mockRejectedValue(new Error('Invalid agent: unexpected end of JSON'));
      const app = mountApp();
      await switchToOppy(app);
      await openImportDialog(app);

      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockGetAgent).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('Invalid agent');
      expect(app.find('.modal').exists()).toBe(true);
    });
  });

  // D10 in the QA plan: the file export writes is the file import reads. Both
  // halves passed on their own while the hand-off between them was broken, so
  // the round trip is asserted end to end here rather than on either side alone.
  describe('export then import', () => {
    it('imports the exact file the export wrote', async () => {
      const document = JSON.stringify({
        name: 'Support Triage',
        model: 'llama3.2',
        specJson: { goal: 'Triage tickets', steps: [{ title: 'Collect' }] },
      });
      mockExportAgent.mockResolvedValue(document);
      mockSaveDialog.mockResolvedValue('C:/tmp/Support Triage.json');
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(AgentLibrary).vm.$emit('export', 'agent-1');
      await flushPromises();

      const written = mockWriteFile.mock.calls.at(-1)?.[1];
      expect(written).toBe(document);

      mockOpenDialog.mockResolvedValue('C:/tmp/Support Triage.json');
      mockReadFile.mockResolvedValue(jsonBytes(String(written)));
      mockImportAgent.mockResolvedValue({ ...agent, id: 'agent-2' });
      await openImportDialog(app);
      await app.find('.modal .btn-primary').trigger('click');
      await flushPromises();

      expect(mockImportAgent).toHaveBeenCalledWith(document);
      expect(mockGetAgent).toHaveBeenCalledWith('agent-2');
      expect(app.find('.modal').exists()).toBe(false);
    });
  });

  describe('save version', () => {
    beforeEach(() => {
      const store = useAgentStore();
      store.state.currentAgent = agent;
      store.state.currentPlan = plan;
    });

    it('saves the version, then writes the copy to the chosen file', async () => {
      mockSavePlanVersion.mockResolvedValue(savedVersion);
      mockSaveDialog.mockResolvedValue('C:/tmp/Support Triage-plan.json');
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(PlanPane).vm.$emit('save-version');
      await flushPromises();

      expect(mockSavePlanVersion).toHaveBeenCalledWith({
        agentId: 'agent-1',
        label: null,
        specJson: plan,
      });
      expect(mockWriteFile).toHaveBeenCalledWith(
        'C:/tmp/Support Triage-plan.json',
        expect.stringContaining('Triage tickets by urgency')
      );
      expect(mockListPlanVersions).toHaveBeenCalledWith('agent-1');
      expect(errorBanner(app)).toBe('');
    });

    it('keeps the saved version when the file dialog is cancelled', async () => {
      mockSavePlanVersion.mockResolvedValue(savedVersion);
      mockSaveDialog.mockResolvedValue(null);
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(PlanPane).vm.$emit('save-version');
      await flushPromises();

      expect(mockSavePlanVersion).toHaveBeenCalled();
      expect(mockWriteFile).not.toHaveBeenCalled();
      expect(mockListPlanVersions).toHaveBeenCalledWith('agent-1');
    });

    it('reports a copy that cannot be written next to the saved version', async () => {
      mockSavePlanVersion.mockResolvedValue(savedVersion);
      mockSaveDialog.mockResolvedValue('C:/readonly/plan.json');
      mockWriteFile.mockRejectedValue(new Error('Access is denied'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(PlanPane).vm.$emit('save-version');
      await flushPromises();

      expect(mockSavePlanVersion).toHaveBeenCalled();
      // The version is safe; the message must not read like the save failed.
      expect(errorBanner(app)).toContain('was saved');
      expect(errorBanner(app)).toContain('file copy failed');
      expect(errorBanner(app)).toContain('Access is denied');
      expect(mockListPlanVersions).toHaveBeenCalledWith('agent-1');
    });

    it('offers no file copy when the version cannot be stored', async () => {
      mockSavePlanVersion.mockRejectedValue(new Error('database is locked'));
      const app = mountApp();
      await switchToOppy(app);

      app.findComponent(PlanPane).vm.$emit('save-version');
      await flushPromises();

      expect(mockSavePlanVersion).toHaveBeenCalled();
      expect(mockSaveDialog).not.toHaveBeenCalled();
      expect(mockWriteFile).not.toHaveBeenCalled();
      expect(errorBanner(app)).toContain('database is locked');
      expect(mockListPlanVersions).not.toHaveBeenCalled();
    });
  });
});
