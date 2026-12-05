import { invoke } from '@tauri-apps/api/core';
import { listen, UnlistenFn } from '@tauri-apps/api/event';
import type {
  Agent,
  AgentListItem,
  AgentPlan,
  Conversation,
  CreateAgentInput,
  CreateConversationInput,
  DbMessage,
  InstalledTemplate,
  OllamaModel,
  OllamaMessage,
  OllamaChatOutput,
  PlanVersion,
  SaveMessageInput,
  SavePlanVersionInput,
  TemplateEntry,
  TemplateSource,
  UpdateAgentInput,
} from '@/types/agent';

// Outside the desktop shell Tauri injects nothing, so every command rejects
// with "Cannot read properties of undefined (reading 'invoke')". Startup code
// checks this before touching the backend instead of showing that as an error.
export function isDesktopShell(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

// Connector IPC types (snake_case to match Rust backend)
interface CreateConnectorInput {
  name: string;
  category: string;
  account_selection: 'personal-default' | 'specific-account' | 'team-default';
  tool_management: {
    connector_id: string;
    preset: 'always-allow' | 'ask-each-time' | 'ask-for-writes-deletes' | 'custom';
    overrides: { tool_id: string; mode: 'allow' | 'ask' | 'deny' }[];
  };
}

interface UpdateConnectorInput {
  id: string;
  name?: string;
  category?: string;
  account_selection?: 'personal-default' | 'specific-account' | 'team-default';
  tool_management?: {
    connector_id: string;
    preset: 'always-allow' | 'ask-each-time' | 'ask-for-writes-deletes' | 'custom';
    overrides: { tool_id: string; mode: 'allow' | 'ask' | 'deny' }[];
  };
}

interface GrantConnectorInput {
  agent_id: string;
  connector_id: string;
  account_id?: string;
}



interface ConnectorBlock {
  id: string;
  name: string;
  category: string;
  account_selection: 'personal-default' | 'specific-account' | 'team-default';
  tool_management: {
    connector_id: string;
    preset: 'always-allow' | 'ask-each-time' | 'ask-for-writes-deletes' | 'custom';
    overrides: { tool_id: string; mode: 'allow' | 'ask' | 'deny' }[];
  };
  is_builtin: boolean;
  is_custom: boolean;
  created_at: string;
  updated_at: string;
}

interface ConnectorGrant {
  agent_id: string;
  connector_id: string;
  account_id: string | null;
  granted_at: string;
}

export async function createAgent(input: CreateAgentInput): Promise<Agent> {
  return invoke('create_agent', { input });
}

export async function getAgent(id: string): Promise<Agent | null> {
  return invoke('get_agent', { id });
}

export async function listAgents(includeStarters?: boolean): Promise<AgentListItem[]> {
  return invoke('list_agents', { includeStarters: includeStarters ?? true });
}

export async function updateAgent(id: string, input: UpdateAgentInput): Promise<Agent> {
  return invoke('update_agent', { id, input });
}

export async function deleteAgent(id: string): Promise<boolean> {
  return invoke('delete_agent', { id });
}

export async function exportAgent(id: string): Promise<string> {
  return invoke('export_agent', { id });
}

export async function importAgent(agentJson: string): Promise<Agent> {
  return invoke('import_agent', { agent_json: agentJson });
}

export async function renameAgent(id: string, newName: string): Promise<Agent> {
  return invoke('rename_agent', { id, newName });
}

export async function duplicateAgent(id: string, newName?: string): Promise<Agent> {
  return invoke('duplicate_agent', { id, newName: newName ?? null });
}

export async function seedStarterAgents(): Promise<string[]> {
  return invoke('seed_starter_agents');
}

export async function ollamaListModels(): Promise<OllamaModel[]> {
  return invoke('ollama_list_models');
}

export async function ollamaPullModel(model: string): Promise<string> {
  return invoke('ollama_pull_model', { model });
}

export async function ollamaChat(
  provider: string,
  model: string,
  messages: OllamaMessage[],
): Promise<OllamaChatOutput> {
  return invoke('ollama_chat', { provider, model, messages });
}

export interface OllamaStreamCallbacks {
  onChunk: (content: string) => void;
  onEnd: () => void;
  onError: (error: string) => void;
}

export type StreamCleanup = () => void;

export async function ollamaChatStream(
  provider: string,
  model: string,
  apiKey: string | null,
  messages: OllamaMessage[],
  callbacks: OllamaStreamCallbacks,
): Promise<StreamCleanup> {
  let isDone = false;
  const unlistens: UnlistenFn[] = [];

  const cleanup: StreamCleanup = () => {
    if (isDone) return;
    isDone = true;
    while (unlistens.length > 0) {
      const u = unlistens.pop();
      try {
        u?.();
      } catch {}
    }
  };

  const chunkUnlisten = await listen<{ content: string }>('ollama-stream-chunk', (event) => {
    if (!isDone) {
      callbacks.onChunk(event.payload.content);
    }
  });
  if (isDone) {
    chunkUnlisten();
  } else {
    unlistens.push(chunkUnlisten);
  }

  const endUnlisten = await listen<{}>('ollama-stream-end', () => {
    if (!isDone) {
      cleanup();
      callbacks.onEnd();
    }
  });
  if (isDone) {
    endUnlisten();
  } else {
    unlistens.push(endUnlisten);
  }

  const errorUnlisten = await listen<{ error: string }>('ollama-stream-error', (event) => {
    if (!isDone) {
      cleanup();
      callbacks.onError(event.payload.error);
    }
  });
  if (isDone) {
    errorUnlisten();
  } else {
    unlistens.push(errorUnlisten);
  }

  // Trigger the Tauri command in the background; do not block returning cleanup
  invoke('ollama_chat_stream', { provider, model, apiKey, messages }).catch((err: any) => {
    if (!isDone) {
      cleanup();
      callbacks.onError(err?.message || String(err));
    }
  });

  return cleanup;
}

export async function ollamaGetDefaultModel(): Promise<string | null> {
  return invoke('ollama_get_default_model');
}

export async function ollamaSetDefaultModel(model: string): Promise<void> {
  return invoke('ollama_set_default_model', { model });
}

export async function ollamaGetProvider(): Promise<string | null> {
  return invoke('ollama_get_provider');
}

export async function ollamaSetProvider(provider: string): Promise<void> {
  return invoke('ollama_set_provider', { provider });
}

export async function ollamaGetApiKey(provider: string): Promise<string | null> {
  return invoke('ollama_get_api_key', { provider });
}

export async function ollamaSetApiKey(provider: string, apiKey: string): Promise<void> {
  return invoke('ollama_set_api_key', { provider, apiKey });
}

export async function createConversation(input: CreateConversationInput): Promise<Conversation> {
  return invoke('create_conversation', { input });
}

export async function loadUserAgents(): Promise<string[]> {
  return invoke('load_user_agents');
}

export async function getConversation(id: string): Promise<Conversation | null> {
  return invoke('get_conversation', { id });
}

export async function listConversations(agentId: string): Promise<Conversation[]> {
  return invoke('list_conversations', { agentId });
}

export async function saveMessage(input: SaveMessageInput): Promise<DbMessage> {
  return invoke('save_message', { input });
}

export async function loadMessages(conversationId: string): Promise<DbMessage[]> {
  return invoke('load_messages', { conversationId });
}

export async function savePlanVersion(input: SavePlanVersionInput): Promise<PlanVersion> {
  return invoke('save_plan_version', { input });
}

export async function listPlanVersions(agentId: string): Promise<PlanVersion[]> {
  return invoke('list_plan_versions', { agentId });
}

export async function restorePlanVersion(versionId: string): Promise<AgentPlan> {
  return invoke('restore_plan_version', { versionId });
}

export async function writeFile(path: string, content: string): Promise<void> {
  return invoke('write_file', { path, content });
}

export async function addTemplateSource(input: { name: string; url: string }): Promise<TemplateSource> {
  return invoke('add_template_source', { input });
}

export async function listTemplateSources(): Promise<TemplateSource[]> {
  return invoke('list_template_sources');
}

export async function fetchTemplates(sourceId: string): Promise<TemplateEntry[]> {
  return invoke('fetch_templates', { sourceId });
}

export async function installTemplate(input: { templateId: string; version: string; sourceId: string }): Promise<{
  agentId: string;
  name: string;
  templateId: string;
  version: string;
}> {
  return invoke('install_template', { input });
}

export async function listInstalledTemplates(): Promise<InstalledTemplate[]> {
  return invoke('list_installed_templates');
}

// Connector IPC
export async function createConnector(input: CreateConnectorInput): Promise<ConnectorBlock> {
  return invoke('create_connector', { input });
}

export async function getConnector(id: string): Promise<ConnectorBlock | null> {
  return invoke('get_connector', { input: { id } });
}

export async function listConnectors(category?: string): Promise<ConnectorBlock[]> {
  return invoke('list_connectors', { input: { category: category ?? null } });
}

export async function updateConnector(input: UpdateConnectorInput): Promise<ConnectorBlock> {
  return invoke('update_connector', { input });
}

export async function deleteConnector(id: string): Promise<boolean> {
  return invoke('delete_connector', { input: { id } });
}

export async function grantConnector(input: GrantConnectorInput): Promise<ConnectorGrant> {
  return invoke('grant_connector', { input });
}

export async function revokeConnector(agentId: string, connectorId: string): Promise<boolean> {
  return invoke('revoke_connector', { input: { agent_id: agentId, connector_id: connectorId } });
}

export async function listConnectorGrants(agentId: string): Promise<ConnectorGrant[]> {
  return invoke('list_connector_grants', { input: { agent_id: agentId } });
}

export async function checkToolApproval(
  toolId: string,
  connectorId: string,
  preset: string,
  overrides?: { tool_id: string; mode: 'allow' | 'ask' | 'deny' }[],
): Promise<{ allowed: boolean; requiresApproval: boolean }> {
  const result = await invoke<{ allowed: boolean; requires_approval: boolean }>(
    'check_tool_approval',
    { toolId, connectorId, preset, overrides },
  );
  return { allowed: result.allowed, requiresApproval: result.requires_approval };
}

// Run IPC types (snake_case to match Rust backend)
interface RunAgentGraphInput {
  agent_id: string;
  mode: 'live' | 'mock';
}

interface PinDataInput {
  agent_id: string;
  node_id: string;
  port_id: string;
  value: any;
}

interface UnpinDataInput {
  agent_id: string;
  node_id: string;
  port_id: string;
}

interface GetPinnedDataInput {
  agent_id: string;
}

interface PinnedDataDto {
  node_id: string;
  port_id: string;
  value: any;
  created_at: string;
}

interface RunStatusDto {
  run_id: string;
  agent_id: string;
  status: string;
  started_at: string;
  ended_at: string | null;
  node_count: number;
}

interface Run {
  id: string;
  graph_id: string;
  graph_hash: string;
  mode: string;
  scope_json: any;
  trigger_json: any | null;
  status: string;
  error_json: any | null;
  started_at: string;
  ended_at: string | null;
}

// Run IPC
export async function runAgentGraph(input: RunAgentGraphInput): Promise<Run> {
  return invoke('run_agent_graph', { input });
}

// Simulation IPC. The canvas graph is session-only, so it is sent to the engine
// instead of being loaded from the database. Shapes mirror the Rust structs,
// which are snake_case; services/simulation.ts builds them from the canvas.

export interface SimulationGraphPayload {
  id: string;
  name: string;
  description: string | null;
  schema_version: number;
  nodes: Array<{
    id: string;
    block_id: string;
    block_version: number;
    position: { x: number; y: number };
    parameters: Record<string, unknown>;
    sub_graph: null;
    is_collapsed: boolean;
  }>;
  edges: Array<{
    id: string;
    source: string;
    source_handle: string;
    target: string;
    target_handle: string;
  }>;
  viewport: null;
  metadata: null;
}

export interface SimulationBlockDefinition {
  id: string;
  version: number;
  name: string;
  description: string | null;
  category: string;
  kind: string;
  origin: string;
  inputs: SimulationBlockPort[];
  outputs: SimulationBlockPort[];
  parameters: SimulationBlockParameter[];
  spec_json: unknown;
}

export interface SimulationBlockPort {
  id: string;
  name: string;
  type: string;
  direction: string;
  required: boolean;
  default_value: unknown;
}

export interface SimulationBlockParameter {
  id: string;
  name: string;
  param_type: string;
  label: string;
  required: boolean;
  default_value: unknown;
  options: string[] | null;
  sensitive: boolean;
}

export interface SimulationValidationIssue {
  severity: 'Error' | 'Warning';
  code: string;
  message: string;
  suggestion: string | null;
  node_path: string | null;
  port_id: string | null;
  edge_id: string | null;
}

export interface SimulationReport {
  validation: {
    valid: boolean;
    errors: SimulationValidationIssue[];
    graph_hash: string;
  };
  run: Run | null;
  nodes: Array<{
    id: string;
    run_id: string;
    parent_node_run_id: string | null;
    node_path: string;
    attempt: number;
    status: string;
    input_json: unknown;
    output_json: unknown;
    error_json: unknown;
    truncated: boolean;
    tokens_in: number | null;
    tokens_out: number | null;
    started_at: string | null;
    ended_at: string | null;
  }>;
}

export async function simulateAgentGraph(input: {
  graph: SimulationGraphPayload;
  definitions: SimulationBlockDefinition[];
  mode: 'Mock' | 'Live';
}): Promise<SimulationReport> {
  return invoke('simulate_agent_graph', { input });
}

export async function pinAgentData(input: PinDataInput): Promise<void> {
  return invoke('pin_agent_data', { input });
}

export async function unpinAgentData(input: UnpinDataInput): Promise<void> {
  return invoke('unpin_agent_data', { input });
}

export async function getPinnedData(input: GetPinnedDataInput): Promise<PinnedDataDto[]> {
  return invoke('get_pinned_data', { input });
}

export async function getRunStatus(input: GetPinnedDataInput): Promise<RunStatusDto | null> {
  return invoke('get_run_status', { input });
}

// Skill IPC (snake_case to match Rust backend)
interface CreateSkillInput {
  agent_id: string;
  name: string;
  description?: string;
  kind: 'create-with-ai' | 'upload-files' | 'write-instructions' | 'add-existing';
  ai_editing_enabled: boolean;
  instructions: string;
}

interface SkillDto {
  id: string;
  name: string;
  description?: string;
  kind: string;
  ai_editing_enabled: boolean;
  instructions: string;
  attached_to: string[];
  created_at: string;
  updated_at: string;
}

export async function createSkill(input: CreateSkillInput): Promise<SkillDto> {
  return invoke('create_skill', { input });
}

export async function listSkills(input: ListSkillsInput): Promise<SkillDto[]> {
  return invoke('list_skills', { input });
}

interface ListSkillsInput {
  agent_id: string;
}

// Knowledge Source IPC
interface CreateKnowledgeSourceInput {
  agent_id: string;
  name: string;
  provider: string;
  source_ids: string[];
  citations_enabled: boolean;
}

interface KnowledgeSourceDto {
  id: string;
  name: string;
  provider: string;
  source_ids: string[];
  citations_enabled: boolean;
  created_at: string;
  updated_at: string;
}

export async function createKnowledgeSource(input: CreateKnowledgeSourceInput): Promise<KnowledgeSourceDto> {
  return invoke('create_knowledge_source', { input });
}

export async function listKnowledgeSources(input: ListKnowledgeSourcesInput): Promise<KnowledgeSourceDto[]> {
  return invoke('list_knowledge_sources', { input });
}

interface ListKnowledgeSourcesInput {
  agent_id: string;
}

// Trigger IPC
interface CreateTriggerInput {
  agent_id: string;
  kind: 'app-trigger' | 'webhook' | 'scheduled' | 'one-time' | 'create-with-ai';
  config: any;
  ai_managed: boolean;
}

interface TriggerDto {
  id: string;
  kind: string;
  config: any;
  ai_managed: boolean;
  created_at: string;
  updated_at: string;
}

export async function createTrigger(input: CreateTriggerInput): Promise<TriggerDto> {
  return invoke('create_trigger', { input });
}

export async function listTriggers(input: ListTriggersInput): Promise<TriggerDto[]> {
  return invoke('list_triggers', { input });
}

interface ListTriggersInput {
  agent_id: string;
}

// Subagent IPC
interface CreateSubagentInput {
  agent_id: string;
  task: string;
  max_concurrent: number;
  wait_for_results: boolean;
  depth_limit: number;
}

interface SubagentDto {
  id: string;
  agent_id: string;
  task: string;
  max_concurrent: number;
  wait_for_results: boolean;
  depth_limit: number;
  created_at: string;
  updated_at: string;
}

export async function createSubagent(input: CreateSubagentInput): Promise<SubagentDto> {
  return invoke('create_subagent', { input });
}

export async function listSubagents(input: ListSubagentsInput): Promise<SubagentDto[]> {
  return invoke('list_subagents', { input });
}

interface ListSubagentsInput {
  agent_id: string;
}

// Ability IPC
interface ListAbilitiesInput {
  agent_id: string;
}

interface AbilityDto {
  kind: string;
  enabled: boolean;
}

export async function listAbilities(input: ListAbilitiesInput): Promise<AbilityDto[]> {
  return invoke('list_abilities', { input });
}

export async function toggleAbility(
  agent_id: string,
  ability_id: string,
  enabled: boolean,
): Promise<void> {
  return invoke('toggle_ability', { agent_id, ability_id, enabled });
}

// Channel IPC
interface CreateChannelInput {
  agent_id: string;
  kind: string;
  config: any;
}

interface ChannelDto {
  id: string;
  kind: string;
  config: any;
  created_at: string;
  updated_at: string;
}

export async function createChannel(input: CreateChannelInput): Promise<ChannelDto> {
  return invoke('create_channel', { input });
}

export async function listChannels(input: ListChannelsInput): Promise<ChannelDto[]> {
  return invoke('list_channels', { input });
}

interface ListChannelsInput {
  agent_id: string;
}
