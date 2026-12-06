# Opifex — AI Agent Builder

[![License](https://img.shields.io/github/license/RadioMan18/opifex)](https://github.com/RadioMan18/opifex/blob/main/LICENSE)
[![Stars](https://img.shields.io/github/stars/RadioMan18/opifex)](https://github.com/RadioMan18/opifex/stargazers)
[![Issues](https://img.shields.io/github/issues/RadioMan18/opifex)](https://github.com/RadioMan18/opifex/issues)
[![Tauri v2](https://img.shields.io/badge/tauri-v2-blue)](https://tauri.app/)
[![Vue 3](https://img.shields.io/badge/vue-3-green)](https://vuejs.org/)
[![Rust](https://img.shields.io/badge/rust-1.77.2%2B-orange)](https://www.rust-lang.org/)

Opifex is a desktop application for building AI agents, written in Tauri v2 (Rust backend) and Vue 3 (TypeScript frontend). It has two workspaces over the same agent: a **Block Studio canvas** where you place, wire and configure blocks yourself, and **Oppy**, a chat wizard that interviews you and drafts the agent's plan.

User documentation lives in **[USER_GUIDE.md](USER_GUIDE.md)**. This README covers what the app is, how it is put together, and how to build and run it.

## Table of Contents

- [Overview](#overview)
- [Features](#features)
- [Architecture & stack](#architecture--stack)
- [Requirements & installation](#requirements--installation)
- [Running Opifex](#running-opifex)
- [Using Opifex](#using-opifex)
- [Data & storage](#data--storage)
- [Testing](#testing)
- [Current status](#current-status)
- [Roadmap](#roadmap)
- [Project documentation](#project-documentation)
- [License](#license)

## Overview

Opifex models an agent as a **graph of typed blocks** — a trigger at the front, LLM, agent and tool blocks in the middle, control-flow and output blocks at the end — with data flowing along connections between ports. Both workspaces edit that idea: the canvas is the direct, structural way, and Oppy is the conversational way.

- **Canvas workspace:** drag blocks from the palette, wire output ports to input ports, configure each block in a six-tab inspector, arrange the graph, and run it.
- **Oppy workspace:** chat with the wizard, confirm when it understands the task, and review or edit the structured plan it produces (goal, steps, tools, knowledge sources, triggers, outputs).

The app is local-first. Agents, conversations, plans and settings live in a SQLite file in the OS app-data directory; models run through Ollama by default, with OpenAI and Anthropic available via your own API keys.

## Features

### Block Studio canvas

- **Block palette** — eight built-in blocks across Triggers, LLM, Agents, Tools, Control Flow, Utilities and Outputs, with categories, search and coloured kind dots. Drag any block onto the canvas.
- **Typed ports and connections** — every block declares typed inputs and outputs; drag from an output handle to an input handle. Duplicate connections and same-node loops are refused.
- **Node inspector with input mapping** — map any input to an upstream block's output, and edit typed parameters (text, numbers, selects, text areas, code, credentials).
- **Undo/redo** — 100-step history over every structural change, with `Ctrl/Cmd+Z` and `Ctrl/Cmd+Shift+Z` / `Ctrl/Cmd+Y`. A node drag is one step; a drag that never moved is none.
- **Auto layout** — layered arrangement by dependency depth, with cycles parked in a trailing column, applied as a single undoable action.
- **Find in graph** — `Ctrl/Cmd+F` highlights matching blocks, shows `n/total`, and steps through matches with Enter.
- **Grouping** — shift-click blocks and press `G` to draw a labelled box behind them; `Shift+G` ungroups.
- **Disable for run** — `B` switches a block out of the run preview without deleting it, shown as a dashed card with an `off` badge.
- **Canvas controls** — zoom cluster with Fit, snap-to-grid toggle, expand/collapse all, and collapsible palette and inspector rails so the canvas can use the full window.

### Runs

- **Run Control bar** under the canvas: **Run simulation** validates the canvas graph with the Rust validator and then walks it through the execution engine in mock mode. Validation errors are listed and block the run; a status chip (Idle, Running, Succeeded, Failed, Cancelled) and a summary with **Clear** follow the run.
- **Run painting** — nodes are badged and bordered by state (succeeded, failed, skipped), edges are recoloured along the executed path, and every connection carries a direction arrowhead. The selected node's simulated status, output and error show in the **Node** tab.
- **Pins** — inspect values pinned to `node:port` pairs and unpin them.

### Agents and content

- **Agent library** — starter agents, your own agents, clone, rename, duplicate, delete, JSON export and import.
- **Starter set** — five read-only agents (Customer Support, Research, RAG Knowledge, Code Review, Content Writer) seeded from `src-tauri/seeds/*.json`.
- **Template marketplace** — add catalogue sources by URL, fetch their templates, and install them with version tracking.
- **Plan versioning** — save, restore and compare named versions of an Oppy plan.

### Agent configuration tabs

- **Tools** — attach or detach tool blocks to an agent node; attaching creates the connection for you.
- **Skills**, **Knowledge sources** and **Triggers** — named instruction sets, grounding providers with citation flags, and trigger kinds (app, webhook, scheduled, one-time, AI-managed). Each tab has its own table: `skills`, `knowledge_sources`, `triggers`.
- **Connectors** — a connector manager component with account selection and per-tool approval presets exists, but is not mounted in the UI yet. Connectors are stored as `block_definitions` rows with `kind = 'tool'` and granted per agent through `agent_grants` (`kind = 'connector'`).

### Models, chat and app shell

- **Ollama integration** — list local models with sizes, pull new ones from inside the app, and stream chat completions.
- **BYOK providers** — OpenAI and Anthropic keys are stored in local settings and used through the same chat surface.
- **Oppy chat** — interview phase, Build Agent confirmation, streaming replies, retry on a failed build, and New Chat.
- **App shell** — light and dark themes (persisted), a utility menu for API keys, agent import and returning to the library, and rails that float over the canvas on narrow windows.

## Architecture & stack

| Layer | Technology |
| --- | --- |
| Desktop shell | Tauri v2 (2.11) |
| Frontend | Vue 3.5 + TypeScript + Vite 6 |
| Canvas | `@vue-flow/core` 1.48 (custom node and edge components) |
| State | Pinia 4 stores |
| Styling | Tailwind CSS v4 plus the app's CSS custom properties |
| Storage | SQLite via `rusqlite` (bundled), in the OS app-data directory |
| LLM providers | Ollama (default), OpenAI, Anthropic |
| Tests | Vitest + happy-dom + Vue Test Utils; `cargo test` for the Rust crates |

### Frontend layout

```
src/
  App.vue                 shell, workspace switch, inspector rails, dialogs
  components/
    AgentCanvas.vue       Vue Flow canvas, controls, shortcuts, groups, search
    BlockPalette.vue      categorised, searchable block list (drag source)
    NodeInspector.vue     input mapping and parameter editors
    RunControl.vue        run trigger, status, run painting
    ChatPane.vue          Oppy interview and conversation
    PlanPane.vue          plan editing, versions, compare
    AgentLibrary.vue      starter/user agents and the template marketplace
    PinPanel.vue          pinned data
    ModelSelector.vue     model list and pull
    canvas/               AgentNode, ConnectorNode, GroupNode, StepEdge, shared card CSS
    inspector/            Tools, Skills, Knowledge, Triggers, Connectors panels
  stores/                 graphStore (graph, history, run paint, groups), agentStore
  services/               ipc.ts (Tauri commands), canvasLayout, simulation, canvasAdapter
  styles/                 app.css (Tailwind entry point), tokens.css (design tokens)
  types/agent.ts          block, graph, plan, connector, run and template types
```

### Rust workspace

| Crate | Responsibility |
| --- | --- |
| `src-tauri` | Tauri app, SQLite schema, command handlers |
| `crates/opifex-core` | Graph/block/run model, migrations, validator, expression evaluation |
| `crates/opifex-engine` | Graph execution engine |
| `crates/opifex-export` | LangGraph (Python) exporter with unsupported-node reporting |
| `crates/opifex-sandbox` | Sandboxed JavaScript execution (`rquickjs`), JSON-lines protocol |
| `crates/opifex-cli` | Headless CLI (`export`, docs) |

Tauri commands are grouped under `src-tauri/src/commands/`: `agent`, `conversation`, `plan`, `run`, `template`, `connector`, `ollama`, `files`.

## Requirements & installation

**Prerequisites**

- **Node.js** (frontend build and dev server)
- **Rust 1.77.2+** with Cargo (backend)
- **Ollama** at `http://localhost:11434` (recommended provider)

```bash
git clone https://github.com/RadioMan18/opifex.git
cd opifex
npm install
```

On Linux, Tauri builds against system WebKitGTK, GTK 3, libsoup 3 and OpenSSL libraries that neither `npm install` nor `cargo` fetches, and `tauri-build` needs the bundled icons as RGBA PNGs. `scripts/setup-linux-dev.sh` checks all of it in one pass, names what is missing and prints the package command for the distribution it finds (or installs it with `--install`):

```bash
scripts/setup-linux-dev.sh
sudo scripts/setup-linux-dev.sh --install
```

## Running Opifex

```bash
# Full desktop app with the Rust backend (agents, runs, library)
cargo tauri dev

# Release build with installers
cargo tauri build
```

On Windows, `run-opifex.bat` builds the frontend, builds the release binary and launches it. The binary is produced at `src-tauri/target/release/app.exe` alongside NSIS and MSI installers.

**Frontend-only mode**

```bash
npm run dev
```

This opens the canvas in a normal browser tab. It is a design-only mode: the app detects that the Tauri backend is absent and skips agent, library and run startup instead of failing noisily. Use it for UI work; use the desktop app for anything that touches data.

## Using Opifex

The full walkthrough is in **[USER_GUIDE.md](USER_GUIDE.md)**. In short:

1. Start the app and pick a model in the top bar (pull one if the list is empty).
2. Create an agent, or clone a starter.
3. Work in **Canvas** to build the graph, or in **Oppy** to have it drafted from a conversation.
4. Drag blocks from the palette; the Entry Point trigger is placed for you on a new canvas.
5. Select a block and configure it in the **Node** tab — input mapping first, then parameters.
6. Wire outputs to inputs; use the **Tools** tab to hand tool blocks to an agent.
7. Run **Auto layout** or arrange by hand.
8. Press **Run simulation** in the Run Control bar, fix whatever validation reports, and read the painted result.
9. Save a plan version or export the agent as JSON.

## Data & storage

SQLite database (`opifex.db`):

- **Windows:** `%APPDATA%\Opifex\opifex.db`
- **macOS:** `~/Library/Application Support/Opifex/opifex.db`
- **Linux:** `~/.local/share/Opifex/opifex.db`

Schema created at startup, from `src-tauri/src/db.rs` and the v2 migrations in `crates/opifex-core/src/migrations.rs`:

- **Core:** `agents`, `conversations`, `messages`, `settings`, `plan_versions`
- **Content:** `template_sources`, `installed_templates`
- **v2 graph and run model:** `block_definitions`, `agent_graphs`, `graph_snapshots`, `runs`, `node_runs`, `pinned_data`, `validation_runs`, `model_capabilities`, `agent_grants`, `agent_settings`
- **Agent attachments:** `skills`, `knowledge_sources`, `triggers`
- **Agent surfaces:** `subagents`, `channels`, `instruction_changes`, `evaluations`, `reflections`, `artifacts`, `setup_steps` (tables exist; only subagents, abilities and channels have commands, and none has a screen)

API keys and the default model/provider are stored in the `settings` table. The theme preference is kept in browser local storage.

## Testing

```bash
# Backend wiring: every #[tauri::command] is registered in generate_handler!, once
npm run check:commands

# Frontend: 94 tests across 13 files (Vitest + happy-dom)
npx vitest run

# Frontend typecheck and production build
npm run build

# Rust: 49 tests across the workspace crates — 7 of them the app-crate IPC modules
# (simulation_ipc, starter_seed, export_import_roundtrip, row_actions,
# connector_grants, conversation_history, pinned_data). Each module can also be run alone:
#   cargo test --manifest-path src-tauri/Cargo.toml --lib <module>
cargo test
```

On Linux, run `scripts/setup-linux-dev.sh` before any of the Rust commands above. The app crate links
WebKitGTK, GTK 3, libsoup 3 and OpenSSL through `-sys` crates and `tauri-build` embeds the icons, so
without those packages and RGBA PNGs the test binary does not build at all; the script checks both
and exits non-zero, which is how the Rust gates become reproducible on a clean machine.

`npm run check:commands` reads `src-tauri/src` and `lib.rs` and fails, naming the file and line, when a `#[tauri::command]` is defined but absent from `generate_handler!`, when a registered name has no definition, or when one is registered twice. A command missing from that list still compiles, so without this check a stub nothing can call looks exactly like a feature.

Frontend tests cover the canvas layout algorithm, the run-trace derivation, run-state rendering, the graph and agent stores, the canvas adapter, the App handlers behind rename, duplicate, export, import and save version (with `ipc.ts` and the Tauri file dialogs mocked), the node inspector's pin affordance, the model selector's Pull dialog (open, cancel, Escape, blank-name refusal, trimmed name, and the dropdown's Pull entry opening the same dialog instead of being saved as a model name), the export→import round trip (the document export writes is handed to import unchanged and reaches the backend byte for byte), the agent library's split between the Starters and Your Agents sections, and Save Version's contract (stored first, file copy optional, a failed save never offering the copy). The Rust crates carry their own unit tests, including validator conformance cases and exporter tests.

## Current status

Opifex is under active development toward a fully persistent block studio. What that means today:

**Working**

- Agent library, starters, cloning, export/import, plan versions and the Oppy chat wizard.
- The canvas as a design surface: blocks, connections, parameters, undo/redo, search, auto layout, grouping, disabling, zoom/fit/snap and expand/collapse.
- Run Control: validation plus a simulated run of the canvas graph, painted onto the cards and wires, with per-block output in the Node tab.
- Ollama listing/pulling and streamed chat, with BYOK keys for OpenAI and Anthropic.
- Light/dark themes and the two-workspace shell.

**Not wired yet**

- **Canvas graphs are not persisted.** The graph lives in a Pinia store for the session; there is no save/load command and it is not attached to the selected agent, even though `agent_graphs` and `graph_snapshots` tables exist. Closing the app loses the graph, its undo history, groups and disabled flags.
- **Runs are simulations, not executions.** Run Control sends the in-memory canvas graph to the engine in mock mode, so every block runtime returns a placeholder instead of calling a model or a tool, and the run is not written to `runs`/`node_runs`. There is no stored-spec or stored-run path either: the `run_agent_graph` command (which loaded an agent's `spec_json` and returned a run that nothing saved) and the `get_run_status` stub were removed, and they come back with canvas persistence and real runtimes. `RunMode` therefore has one variant, `Mock`: a request that asks for a live run fails to parse instead of being simulated under a live label, and the variant returns with the runtimes that can honour it.
- **Validation runs only when you press Run simulation.** The validator (missing/multiple triggers, cycles, dangling edges, type mismatches, unknown ports, unconnected required inputs) is wired to that button and its errors also mark the named cards, but nothing validates as you edit or before saving. The store's client-side check is unused.
- **Disabled blocks are honoured by simulation only** — the flag is canvas state, applied when the graph is sent for a run and lost on restart.
- **The agent attachment tables are new and untested end to end.** `skills`, `knowledge_sources` and `triggers` now exist and match their commands column for column, and connector grants pass their constraint, but nothing exercises the round trip through the desktop app yet.
- **Pins are stored but not consumed.** A finished run's value can be pinned from the Node tab and unpinned from the Pins tab, and the engine can seed pinned values into a node's inputs, but every block runtime ignores its inputs, so a pin changes nothing in the next run.
- Provider selection has a stored setting but no control in the top bar.
- Subagents, abilities and channels have Tauri commands but no screens. Evaluations, reflections, artifacts, instruction changes, setup steps and messaging modes have tables only: their speculative commands were never registered and have been removed, so a missing command now means "not built" rather than "half built".

## Roadmap

1. **Persist the canvas** — save and load `agent_graphs` per agent, with snapshot restore, so the studio survives a restart.
2. **Live execution** — replace the mock node runtimes with real model and tool calls, persist `runs` and `node_runs`, and drive Run Control from the stored run.
3. **Validation in the loop** — run the validator on change as well as on run, and surface errors on nodes and edges continuously.
4. **Finish the agent surfaces** — the connector UI and approval flow, subagents, abilities and channels.
5. **Plan-to-graph** — turn an Oppy plan into a starting graph so the two workspaces build on each other.
6. **Export pipeline** — expose the LangGraph exporter and the headless CLI from the app.

## Project documentation

- **[USER_GUIDE.md](USER_GUIDE.md)** — end-user walkthrough, feature reference, shortcuts, troubleshooting, known limits.
- **[CHANGELOG.md](CHANGELOG.md)** — release history.
- `docs/` — UI design spec, implementation checklist, and the block catalogue under `docs/blocks/`.
- `plans/` — the v2.0.0 build plans and AI-DLC implementation plan.

## License

MIT — see [LICENSE](LICENSE).

---

Built with ❤️ using Tauri v2, Vue 3 and Rust.
