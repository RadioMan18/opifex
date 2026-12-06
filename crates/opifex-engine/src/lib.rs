//! Opifex execution engine — scheduler, node runtime, and providers.
//! Phase 3: Core engine for executing block graphs node-by-node with
//! pinned data support, cancellation, and one run mode: mock.

use opifex_core::{
    store::{NodeExecutionInput, NodeRun, NodeRunStatus, Run, RunMode, RunStatus},
    validator::{BlockDefinition, GraphValidator, ValidationResult},
    AgentGraph, NodeInstance,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Result of executing a single node.
#[derive(Debug, Clone)]
pub struct NodeExecutionResult {
    pub node_id: String,
    pub status: NodeRunStatus,
    pub output: Option<Value>,
    pub error: Option<String>,
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
}

/// The execution engine manages running agent graphs node-by-node.
/// It supports acyclic graphs, validates before execution, and
/// tracks per-node execution state.
pub struct ExecutionEngine {
    /// The graph being executed.
    graph: Arc<RwLock<AgentGraph>>,
    /// Current run state.
    run: Arc<RwLock<Option<Run>>>,
    /// Node run states keyed by node id.
    node_runs: Arc<RwLock<HashMap<String, NodeRun>>>,
    /// Pinned node outputs keyed by "node_id:port_id".
    pinned_data: Arc<RwLock<HashMap<String, Value>>>,
    /// Whether execution should stop on error.
    stop_on_error: bool,
}

impl ExecutionEngine {
    /// Create a new execution engine for the given graph.
    pub fn new(graph: AgentGraph) -> Self {
        Self {
            graph: Arc::new(RwLock::new(graph)),
            run: Arc::new(RwLock::new(None)),
            node_runs: Arc::new(RwLock::new(HashMap::new())),
            pinned_data: Arc::new(RwLock::new(HashMap::new())),
            stop_on_error: true,
        }
    }

    /// Set whether execution stops on the first node error.
    pub fn set_stop_on_error(&mut self, stop: bool) {
        self.stop_on_error = stop;
    }

    /// Pin a node output value for iterative development.
    pub async fn pin_data(&self, node_id: &str, port_id: &str, value: Value) -> Result<(), String> {
        let key = format!("{}:{}", node_id, port_id);
        self.pinned_data.write().await.insert(key, value);
        Ok(())
    }

    /// Unpin a node output value.
    pub async fn unpin_data(&self, node_id: &str, port_id: &str) -> Result<(), String> {
        let key = format!("{}:{}", node_id, port_id);
        self.pinned_data.write().await.remove(&key);
        Ok(())
    }

    /// Get all pinned data.
    pub async fn get_pinned_data(&self) -> HashMap<String, Value> {
        self.pinned_data.read().await.clone()
    }

    /// Check if a node output is pinned.
    pub async fn is_pinned(&self, node_id: &str, port_id: &str) -> bool {
        let key = format!("{}:{}", node_id, port_id);
        self.pinned_data.read().await.contains_key(&key)
    }

    /// Get the current run, if any.
    pub async fn current_run(&self) -> Option<Run> {
        self.run.read().await.clone()
    }

    /// Get all node runs for the current run.
    pub async fn node_runs(&self) -> Vec<NodeRun> {
        self.node_runs.read().await.values().cloned().collect()
    }

    /// Start executing the graph. Returns the run id.
    pub async fn start_run(&self, mode: RunMode) -> Result<String, String> {
        let graph = self.graph.read().await.clone();

        // Validate the graph before running (cycle detection, etc.)
        self.validate_graph(&graph).await?;

        let run_id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();

        let run = Run {
            id: run_id.clone(),
            graph_id: graph.id.clone(),
            graph_hash: graph.compute_hash(),
            mode,
            scope_json: serde_json::json!({}),
            trigger_json: None,
            status: RunStatus::Running,
            error_json: None,
            started_at: now,
            ended_at: None,
        };

        // Initialize node runs for all nodes in topological order.
        let mut node_runs = HashMap::new();
        let execution_order = self.compute_execution_order(&graph)?;
        for node_id in &execution_order {
            node_runs.insert(
                node_id.clone(),
                NodeRun::new(run_id.clone(), node_id.clone()),
            );
        }

        self.run.write().await.replace(run);
        self.node_runs.write().await.extend(node_runs);

        Ok(run_id)
    }

    /// Execute the graph from start to finish.
    /// Returns the final run result.
    pub async fn run_graph(&self, mode: RunMode) -> Result<Run, String> {
        let _run_id = self.start_run(mode).await?;
        let graph = self.graph.read().await.clone();
        let execution_order = self.compute_execution_order(&graph)?;

        for node_id in &execution_order {
            let node = graph
                .nodes
                .iter()
                .find(|n| n.id == *node_id)
                .ok_or_else(|| format!("Node not found: {}", node_id))?;

            let result = self.execute_node(node).await;

            // Update node run status.
            {
                let mut node_runs = self.node_runs.write().await;
                if let Some(node_run) = node_runs.get_mut(node_id) {
                    node_run.status = result.status.clone();
                    node_run.output_json = result.output.clone();
                    node_run.error_json = result.error.clone().map(|e| serde_json::json!(e));
                    node_run.tokens_in = result.tokens_in;
                    node_run.tokens_out = result.tokens_out;
                    let now = chrono::Utc::now().to_rfc3339();
                    node_run.started_at = Some(now.clone());
                    node_run.ended_at = Some(now);
                }
            }

            // If we should stop on error and this node failed, stop.
            if self.stop_on_error && result.status == NodeRunStatus::Failed {
                let error_msg = result.error.unwrap_or_default();
                let mut run = self.run.write().await;
                if let Some(r) = run.as_mut() {
                    r.status = RunStatus::Failed;
                    r.error_json = Some(serde_json::json!(error_msg));
                    r.ended_at = Some(chrono::Utc::now().to_rfc3339());
                }
                return Err(format!(
                    "Execution stopped at node {}: {}",
                    node_id,
                    error_msg
                ));
            }
        }

        // Mark run as completed.
        {
            let mut run = self.run.write().await;
            if let Some(r) = run.as_mut() {
                r.status = RunStatus::Succeeded;
                r.ended_at = Some(chrono::Utc::now().to_rfc3339());
            }
        }

        Ok(self.run.read().await.clone().unwrap())
    }

    /// Execute a single node.
    async fn execute_node(&self, node: &NodeInstance) -> NodeExecutionResult {
        let node_id = node.id.clone();

        // Check if any required inputs are pinned and use those values.
        let pinned_inputs = self.get_pinned_inputs(node).await;

        // Build the execution input.
        let exec_input = NodeExecutionInput {
            graph_id: self.graph.read().await.id.clone(),
            node_id,
            inputs: pinned_inputs,
            pinned_overrides: HashMap::new(),
        };

        // Dispatch based on block kind.
        let result = match node.block_id.as_str() {
            "builtin:input" => self.execute_input(node).await,
            "builtin:llm-prompt" => self.execute_llm_prompt(node, exec_input).await,
            "builtin:structured-llm" => self.execute_structured_llm(node, exec_input).await,
            "builtin:agent" => self.execute_agent(node, exec_input).await,
            "builtin:http-request" => self.execute_http_request(node, exec_input).await,
            "builtin:condition" => self.execute_condition(node, exec_input).await,
            "builtin:loop-for-each" => self.execute_loop(node, exec_input).await,
            "builtin:merge" => self.execute_merge(node, exec_input).await,
            "builtin:code-js" => self.execute_code_js(node, exec_input).await,
            "builtin:final-answer" => self.execute_final_answer(node, exec_input).await,
            block_id => NodeExecutionResult {
                node_id: node.id.clone(),
                status: NodeRunStatus::Failed,
                output: None,
                error: Some(format!("Unknown block type: {}", block_id)),
                tokens_in: None,
                tokens_out: None,
            },
        };

        result
    }

    /// Get pinned input values for a node.
    async fn get_pinned_inputs(&self, node: &NodeInstance) -> HashMap<String, Value> {
        let mut inputs = HashMap::new();

        // Check each edge targeting this node for pinned source port values
        let graph = self.graph.read().await;
        for edge in &graph.edges {
            if edge.target == node.id {
                let key = format!("{}:{}", edge.source, edge.source_handle);
                if let Some(value) = self.pinned_data.read().await.get(&key) {
                    inputs.insert(edge.target_handle.clone(), value.clone());
                }
            }
        }
        inputs
    }

    /// Compute topological execution order for the graph.
    fn compute_execution_order(&self, graph: &AgentGraph) -> Result<Vec<String>, String> {
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        let mut in_degree: HashMap<String, usize> = HashMap::new();

        // Initialize all nodes.
        for node in &graph.nodes {
            in_degree.insert(node.id.clone(), 0);
        }

        // Build adjacency list and in-degrees.
        for edge in &graph.edges {
            adj.entry(edge.source.clone()).or_default().push(edge.target.clone());
            *in_degree.get_mut(&edge.target).unwrap() += 1;
        }

        // Kahn's algorithm.
        let mut queue: VecDeque<String> = in_degree
            .iter()
            .filter(|(_, &deg)| deg == 0)
            .map(|(id, _)| id.clone())
            .collect();
        let mut order = Vec::new();

        while let Some(node_id) = queue.pop_front() {
            order.push(node_id.clone());
            if let Some(neighbors) = adj.get(&node_id) {
                for neighbor in neighbors {
                    let deg = in_degree.get_mut(neighbor).unwrap();
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(neighbor.clone());
                    }
                }
            }
        }

        if order.len() != graph.nodes.len() {
            return Err("Graph contains a cycle".to_string());
        }

        Ok(order)
    }

    /// Validate the graph before execution.
    async fn validate_graph(&self, graph: &AgentGraph) -> Result<(), String> {
        // Check for cycles.
        self.compute_execution_order(graph)?;

        // Check for at least one trigger.
        let has_trigger = graph.nodes.iter().any(|n| n.block_id == "builtin:input");
        if !has_trigger {
            return Err("Graph has no trigger (Input) block".to_string());
        }

        Ok(())
    }

    /// Execute an input block (trigger).
    async fn execute_input(&self, _node: &NodeInstance) -> NodeExecutionResult {
        // Input block is a trigger — it produces output from the trigger source.
        // For now, return a placeholder; in a real system this would come from
        // the trigger source (chat message, webhook, etc.).
        NodeExecutionResult {
            node_id: "input".to_string(),
            status: NodeRunStatus::Succeeded,
            output: None,
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute an LLM prompt block.
    async fn execute_llm_prompt(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        // This would call the LLM provider (Ollama/OpenAI/Anthropic).
        // For Phase 3, return a placeholder result.
        NodeExecutionResult {
            node_id: "llm".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"completion": "LLM response placeholder"})),
            error: None,
            tokens_in: Some(10),
            tokens_out: Some(5),
        }
    }

    /// Execute a structured LLM block.
    async fn execute_structured_llm(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "structured-llm".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"result": {}})),
            error: None,
            tokens_in: Some(10),
            tokens_out: Some(5),
        }
    }

    /// Execute an agent block.
    async fn execute_agent(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "agent".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"answer": "Agent response placeholder"})),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute an HTTP request block.
    async fn execute_http_request(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "http-request".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"response": {}})),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute a condition block.
    async fn execute_condition(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "condition".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"true": null})),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute a loop block.
    async fn execute_loop(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "loop".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"results": []})),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute a merge block.
    async fn execute_merge(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "merge".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!([])),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute a code (JS) block.
    async fn execute_code_js(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        // Code blocks run in the QuickJS sandbox sidecar.
        // For Phase 3, this delegates to the Tauri sidecar.
        NodeExecutionResult {
            node_id: "code-js".to_string(),
            status: NodeRunStatus::Succeeded,
            output: Some(serde_json::json!({"output": null})),
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }

    /// Execute a final answer block.
    async fn execute_final_answer(
        &self,
        _node: &NodeInstance,
        _input: NodeExecutionInput,
    ) -> NodeExecutionResult {
        NodeExecutionResult {
            node_id: "final-answer".to_string(),
            status: NodeRunStatus::Succeeded,
            output: None,
            error: None,
            tokens_in: None,
            tokens_out: None,
        }
    }
}

/// The result of a simulated run.
///
/// `validation` is always filled in. `run` is `None` when the validator refused
/// the graph, and `nodes` then stays empty because nothing was executed. A node
/// that fails mid-run is still reported: `run` carries the failed header and
/// `nodes` the rows the engine reached.
#[derive(Debug, Clone, Serialize)]
pub struct SimulationReport {
    pub validation: ValidationResult,
    pub run: Option<Run>,
    pub nodes: Vec<NodeRun>,
}

/// A simulation request as the frontend sends it.
///
/// The canvas graph is session-only, so it travels with the request instead of
/// being loaded from the database. `definitions` are the block templates the
/// validator needs to resolve node kinds and port types.
#[derive(Debug, Clone, Deserialize)]
pub struct SimulationRequest {
    pub graph: AgentGraph,
    pub definitions: Vec<BlockDefinition>,
    pub mode: RunMode,
}

impl SimulationRequest {
    pub async fn into_report(self) -> Result<SimulationReport, String> {
        simulate_graph(self.graph, self.definitions, self.mode).await
    }
}

/// Validate a graph and, if it passes, simulate it in `mode`.
///
/// Validation runs first so a graph that cannot execute is reported as
/// unbuildable rather than as a failed run. The scheduler, validation, pinned
/// inputs and stop-on-error policy are the real engine; only the block runtimes
/// return placeholders, which is what makes this a simulation rather than a mock
/// of the scheduler. `mode` is always `Mock` — see `RunMode`.
pub async fn simulate_graph(
    graph: AgentGraph,
    definitions: Vec<BlockDefinition>,
    mode: RunMode,
) -> Result<SimulationReport, String> {
    let definition_map: HashMap<(String, u32), BlockDefinition> = definitions
        .into_iter()
        .map(|definition| ((definition.id.clone(), definition.version), definition))
        .collect();

    let validation = GraphValidator::new(&graph, &definition_map).validate();
    if !validation.valid {
        return Ok(SimulationReport {
            validation,
            run: None,
            nodes: Vec::new(),
        });
    }

    let engine = ExecutionEngine::new(graph);
    let outcome = engine.run_graph(mode).await;

    let run = match engine.current_run().await {
        Some(run) => run,
        // `start_run` rejects before it allocates a run, so nothing was executed
        // and there is no header to paint.
        None => {
            return Err(outcome
                .err()
                .unwrap_or_else(|| "the engine did not start a run".to_string()))
        }
    };

    let mut nodes = engine.node_runs().await;
    nodes.sort_by(|a, b| a.node_path.cmp(&b.node_path));

    Ok(SimulationReport {
        validation,
        run: Some(run),
        nodes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use opifex_core::validator::{BlockKind, BlockOrigin};
    use opifex_core::EdgeInstance;
    use opifex_core::BlockPort;
    use opifex_core::PortDirection;
    use opifex_core::PortType;

    fn make_test_graph() -> AgentGraph {
        AgentGraph {
            id: "test-graph".to_string(),
            name: "Test Graph".to_string(),
            description: None,
            schema_version: 1,
            nodes: vec![
                NodeInstance {
                    id: "n1".to_string(),
                    block_id: "builtin:input".to_string(),
                    block_version: 1,
                    position: opifex_core::Position { x: 0.0, y: 0.0 },
                    parameters: HashMap::new(),
                    sub_graph: None,
                    is_collapsed: false,
                },
                NodeInstance {
                    id: "n2".to_string(),
                    block_id: "builtin:llm-prompt".to_string(),
                    block_version: 1,
                    position: opifex_core::Position { x: 200.0, y: 0.0 },
                    parameters: HashMap::new(),
                    sub_graph: None,
                    is_collapsed: false,
                },
                NodeInstance {
                    id: "n3".to_string(),
                    block_id: "builtin:final-answer".to_string(),
                    block_version: 1,
                    position: opifex_core::Position { x: 400.0, y: 0.0 },
                    parameters: HashMap::new(),
                    sub_graph: None,
                    is_collapsed: false,
                },
            ],
            edges: vec![
                EdgeInstance {
                    id: "e1".to_string(),
                    source: "n1".to_string(),
                    source_handle: "message".to_string(),
                    target: "n2".to_string(),
                    target_handle: "message".to_string(),
                },
                EdgeInstance {
                    id: "e2".to_string(),
                    source: "n2".to_string(),
                    source_handle: "completion".to_string(),
                    target: "n3".to_string(),
                    target_handle: "message".to_string(),
                },
            ],
            viewport: None,
            metadata: None,
        }
    }

    #[tokio::test]
    async fn test_execution_order() {
        let graph = make_test_graph();
        let engine = ExecutionEngine::new(graph);
        let order = engine
            .compute_execution_order(&engine.graph.read().await.clone())
            .unwrap();
        assert_eq!(order.len(), 3);
        assert_eq!(order[0], "n1");
        assert_eq!(order[1], "n2");
        assert_eq!(order[2], "n3");
    }

    #[tokio::test]
    async fn test_cycle_detection() {
        let mut graph = make_test_graph();
        // Add a cycle: n3 -> n1
        graph.edges.push(EdgeInstance {
            id: "e3".to_string(),
            source: "n3".to_string(),
            source_handle: "output".to_string(),
            target: "n1".to_string(),
            target_handle: "message".to_string(),
        });
        let engine = ExecutionEngine::new(graph);
        let result = engine.compute_execution_order(&engine.graph.read().await.clone());
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_pin_data() {
        let engine = ExecutionEngine::new(make_test_graph());
        let value = serde_json::json!({"pinned": true});
        engine.pin_data("n1", "message", value.clone()).await.unwrap();
        assert!(engine.is_pinned("n1", "message").await);
        assert!(!engine.is_pinned("n2", "message").await);
        engine.unpin_data("n1", "message").await.unwrap();
        assert!(!engine.is_pinned("n1", "message").await);
    }

    #[tokio::test]
    async fn test_run_graph() {
        let engine = ExecutionEngine::new(make_test_graph());
        let run = engine.run_graph(RunMode::Mock).await.unwrap();
        assert_eq!(run.status, RunStatus::Succeeded);
        assert!(run.ended_at.is_some());
    }

    // --- simulation -------------------------------------------------------

    fn port(id: &str, port_type: PortType, direction: PortDirection, required: bool) -> BlockPort {
        BlockPort {
            id: id.to_string(),
            name: id.to_string(),
            r#type: port_type,
            direction,
            required,
            default_value: None,
        }
    }

    fn definition(
        id: &str,
        kind: BlockKind,
        inputs: Vec<BlockPort>,
        outputs: Vec<BlockPort>,
    ) -> BlockDefinition {
        BlockDefinition {
            id: id.to_string(),
            version: 1,
            name: id.to_string(),
            description: None,
            category: "test".to_string(),
            kind,
            origin: BlockOrigin::User,
            inputs,
            outputs,
            parameters: vec![],
            spec_json: serde_json::json!({}),
        }
    }

    fn node(id: &str, block_id: &str) -> NodeInstance {
        NodeInstance {
            id: id.to_string(),
            block_id: block_id.to_string(),
            block_version: 1,
            position: opifex_core::Position { x: 0.0, y: 0.0 },
            parameters: HashMap::new(),
            sub_graph: None,
            is_collapsed: false,
        }
    }

    /// Trigger → prompt → final answer, wired through real port ids so the
    /// validator has definitions to check against.
    fn simulation_fixture() -> (AgentGraph, Vec<BlockDefinition>) {
        let graph = AgentGraph {
            id: "g-sim".to_string(),
            name: "Simulation".to_string(),
            description: None,
            schema_version: 1,
            nodes: vec![
                node("n1", "builtin:input"),
                node("n2", "builtin:llm-prompt"),
                node("n3", "builtin:final-answer"),
            ],
            edges: vec![
                EdgeInstance {
                    id: "e1".to_string(),
                    source: "n1".to_string(),
                    source_handle: "message".to_string(),
                    target: "n2".to_string(),
                    target_handle: "message".to_string(),
                },
                EdgeInstance {
                    id: "e2".to_string(),
                    source: "n2".to_string(),
                    source_handle: "completion".to_string(),
                    target: "n3".to_string(),
                    target_handle: "message".to_string(),
                },
            ],
            viewport: None,
            metadata: None,
        };
        let definitions = vec![
            definition(
                "builtin:input",
                BlockKind::Trigger,
                vec![],
                vec![port("message", PortType::String, PortDirection::Output, false)],
            ),
            definition(
                "builtin:llm-prompt",
                BlockKind::LLM,
                vec![port("message", PortType::String, PortDirection::Input, true)],
                vec![port("completion", PortType::String, PortDirection::Output, false)],
            ),
            definition(
                "builtin:final-answer",
                BlockKind::Output,
                vec![port("message", PortType::String, PortDirection::Input, true)],
                vec![],
            ),
        ];
        (graph, definitions)
    }

    /// The payload `services/simulation.ts` builds for the canvas in its own
    /// test, verbatim. It pins the frontend/engine contract: camelCase on the
    /// canvas, snake_case on the wire, PascalCase enums.
    const CANVAS_PAYLOAD: &str = r#"{
        "graph": {
            "id": "graph-1",
            "name": "Canvas",
            "description": null,
            "schema_version": 1,
            "nodes": [
                {"id":"n1","block_id":"builtin:input","block_version":1,"position":{"x":0,"y":0},"parameters":{},"sub_graph":null,"is_collapsed":false},
                {"id":"n2","block_id":"builtin:llm-prompt","block_version":1,"position":{"x":200,"y":0},"parameters":{},"sub_graph":null,"is_collapsed":false},
                {"id":"n3","block_id":"builtin:final-answer","block_version":1,"position":{"x":400,"y":0},"parameters":{},"sub_graph":null,"is_collapsed":false}
            ],
            "edges": [
                {"id":"e1","source":"n1","source_handle":"message","target":"n2","target_handle":"message"},
                {"id":"e2","source":"n2","source_handle":"completion","target":"n3","target_handle":"message"}
            ],
            "viewport": null,
            "metadata": null
        },
        "definitions": [
            {"id":"builtin:input","version":1,"name":"Entry Point","description":null,"category":"Triggers","kind":"Trigger","origin":"User",
             "inputs":[],
             "outputs":[{"id":"message","name":"Message","type":"String","direction":"Output","required":false,"default_value":null}],
             "parameters":[],"spec_json":{}},
            {"id":"builtin:llm-prompt","version":1,"name":"Prompt Weaver","description":null,"category":"LLM","kind":"LLM","origin":"User",
             "inputs":[{"id":"system","name":"System","type":"String","direction":"Input","required":false,"default_value":null},
                       {"id":"message","name":"Message","type":"String","direction":"Input","required":true,"default_value":null}],
             "outputs":[{"id":"completion","name":"Completion","type":"String","direction":"Output","required":false,"default_value":null}],
             "parameters":[{"id":"model","name":"model","param_type":"String","label":"Model","required":false,"default_value":"llama3.2","options":null,"sensitive":false}],
             "spec_json":{}},
            {"id":"builtin:final-answer","version":1,"name":"Final Answer","description":null,"category":"Output","kind":"Output","origin":"User",
             "inputs":[{"id":"message","name":"Message","type":"String","direction":"Input","required":true,"default_value":null}],
             "outputs":[],"parameters":[],"spec_json":{}}
        ],
        "mode": "Mock"
    }"#;

    #[tokio::test]
    async fn test_canvas_payload_runs_and_reports_shapes() {
        let request: SimulationRequest =
            serde_json::from_str(CANVAS_PAYLOAD).expect("the frontend payload must deserialise");
        let report = request.into_report().await.unwrap();

        assert!(report.validation.valid, "unexpected errors: {:?}", report.validation.errors);

        // What services/simulation.ts reads back.
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["validation"]["valid"], true);
        assert_eq!(json["run"]["status"], "Succeeded");
        assert_eq!(json["run"]["mode"], "Mock");
        let nodes = json["nodes"].as_array().expect("node rows");
        assert_eq!(nodes.len(), 3);
        let prompt = nodes
            .iter()
            .find(|row| row["node_path"] == "n2")
            .expect("the prompt node row");
        assert_eq!(prompt["status"], "Succeeded");
        assert!(prompt["output_json"].is_object());
    }

    #[tokio::test]
    async fn test_simulate_graph_reports_every_node() {
        let (graph, definitions) = simulation_fixture();
        let report = simulate_graph(graph, definitions, RunMode::Mock).await.unwrap();

        assert!(report.validation.valid, "unexpected errors: {:?}", report.validation.errors);
        let run = report.run.expect("a run header");
        assert_eq!(run.status, RunStatus::Succeeded);
        assert_eq!(run.mode, RunMode::Mock);
        assert!(run.ended_at.is_some(), "a finished run carries an end time");

        assert_eq!(report.nodes.len(), 3);
        for row in &report.nodes {
            assert_eq!(row.status, NodeRunStatus::Succeeded, "node {} did not run", row.node_path);
            assert!(row.ended_at.is_some(), "node {} has no end time", row.node_path);
        }

        let prompt = report.nodes.iter().find(|r| r.node_path == "n2").unwrap();
        assert!(prompt.output_json.is_some(), "the prompt node should report output");
    }

    #[tokio::test]
    async fn test_simulate_graph_blocks_invalid_graph() {
        let (mut graph, definitions) = simulation_fixture();
        graph.nodes.push(node("n4", "builtin:input"));

        let report = simulate_graph(graph, definitions, RunMode::Mock).await.unwrap();

        assert!(!report.validation.valid);
        assert!(report
            .validation
            .errors
            .iter()
            .any(|e| e.code == "MULTIPLE_TRIGGERS"));
        assert!(report.run.is_none(), "an invalid graph must not execute");
        assert!(report.nodes.is_empty());
    }

    #[tokio::test]
    async fn test_simulate_graph_reports_failed_node() {
        let (mut graph, mut definitions) = simulation_fixture();
        // The engine has no runtime for this block, so the node fails.
        graph.nodes[1].block_id = "builtin:teleport".to_string();
        graph.edges[1].source_handle = "result".to_string();
        definitions.retain(|d| d.id != "builtin:llm-prompt");
        definitions.push(definition(
            "builtin:teleport",
            BlockKind::Utility,
            vec![port("message", PortType::String, PortDirection::Input, true)],
            vec![port("result", PortType::String, PortDirection::Output, false)],
        ));

        let report = simulate_graph(graph, definitions, RunMode::Mock).await.unwrap();

        let run = report.run.expect("a failed run still has a header");
        assert_eq!(run.status, RunStatus::Failed);

        let failed = report
            .nodes
            .iter()
            .find(|r| r.node_path == "n2")
            .expect("the failing node has a row");
        assert_eq!(failed.status, NodeRunStatus::Failed);
        assert!(failed.error_json.is_some());

        // stop_on_error: the downstream node must not report as executed.
        let downstream = report
            .nodes
            .iter()
            .find(|r| r.node_path == "n3")
            .expect("the downstream node has a row");
        assert_ne!(downstream.status, NodeRunStatus::Succeeded);
    }
}
