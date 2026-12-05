# Opifex — User Guide

Opifex is a desktop application for designing AI agents as a graph of blocks. You place blocks on a canvas, wire their ports together, configure them, and run the result. A second workspace, **Oppy**, interviews you in chat and drafts the agent's plan for you.

This guide follows one continuous workflow — from opening the app to running and exporting an agent — and then documents everything that sits outside that path as **Additions to the app**.

**Contents**

- [Before you begin](#before-you-begin)
- [The main workflow](#the-main-workflow)
- [Additions to the app](#additions-to-the-app)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Block reference](#block-reference)
- [What is saved, and where](#what-is-saved-and-where)
- [Troubleshooting](#troubleshooting)
- [Known limits](#known-limits)
- [Glossary](#glossary)

---

## Before you begin

| You need | Why |
| --- | --- |
| Windows, macOS or Linux desktop | Opifex is a Tauri app; the agent library, runs and settings live in its Rust backend. |
| [Ollama](https://ollama.com) running locally | The default model provider. Opifex talks to it at `http://localhost:11434`. |
| At least one pulled model | The top bar's model list is empty without one. `ollama pull llama3.2` is a fine start. |
| OpenAI or Anthropic API key (optional) | Only if you want to chat with a hosted provider instead of a local model. |

### Starting the app

- **Release build:** run the installed Opifex application, or `./run-opifex.bat` on Windows to build and launch it.
- **From source:** `npm install`, then `cargo tauri dev` for the full desktop app.
- **Frontend only:** `npm run dev` opens the canvas in an ordinary browser tab. This is a design-only mode: the agent library, chat and runs need the desktop backend, so they are skipped deliberately and the app stays quiet about it. Use it to sketch graphs, not to run them.

---

## The main workflow

The path below is the intended way to build an agent: **choose a workspace → create an agent → place blocks → configure them → wire them → arrange → run → read the result → save.**

### Step 1 — Open the app and read the top bar

The top bar is the same in both workspaces:

- **Opifex** — product name, left.
- **Model** — the model dropdown and its **Pull** button, centre.
- **New Agent** — creates an agent, right.
- **Canvas / Oppy** — the workspace switch, a two-way segmented control.
- **⋯** — utility menu: *API Keys*, *Import Agent*, *Return to Library* (when an agent is open), and the light/dark theme switch.

Under the bar, a red strip appears only when something failed; it shows the error text.

### Step 2 — Choose your workspace

- **Canvas** — you build the agent by hand, block by block. This is the design surface.
- **Oppy** — you describe the agent in chat and Oppy drafts a structured plan.

You can switch at any time. The canvas button *Switch to Oppy* and the top-bar segment both do the same thing. Work in progress stays put when you switch, because both workspaces are just views over the same session.

### Step 3 — Create or select an agent

Press **New Agent** (or `Ctrl/Cmd+N`). Give it a name and an optional description, then **Create Agent**.

The agent library holds:

- **Starter Agents** — shipped read-only examples. Open one to inspect it, or press **Clone** to get an editable copy.
- **Your Agents** — your own, with **Clone**, **Export** and **Delete** on each row.
- **Template Marketplace** — add a template source URL, fetch its catalogue, and install a template. Installed templates are recorded with their version so you can see what you already have.

Selecting an agent makes it current: its name heads the Oppy chat and its Skills, Knowledge and Triggers tabs fill in. The canvas keeps its own in-session graph — selecting an agent does not load a graph, because canvas graphs are not saved yet (see [Known limits](#known-limits)).

> **Run simulation** does not need a selected agent. It runs the graph on the canvas, which is why the button is enabled by blocks rather than by an agent.

### Step 4 — Place your first blocks

A new canvas is never empty: the **Entry Point** trigger is placed for you, because a graph is not valid without one.

To add another block, drag it from the **Block Palette** on the left onto the canvas. The palette groups blocks by category (Triggers, LLM, Agents, Tools, Control Flow, Utilities, Outputs) and its search box filters by name, category or description. A card shows the block's kind as a coloured dot, its description, and its first two input and output ports.

Drop position becomes the node's position, so place blocks roughly where you want them; arrange precisely in Step 7.

### Step 5 — Configure a block in the inspector

Click a node. The right-hand rail has six tabs; **Node** is the one that configures the selected block.

**Input Mapping.** Each input port of the block gets a dropdown listing every output port of every *upstream* node, shown as `Block name → Port name`. Picking one declares where that input's value comes from. Mapping lives inside the node rather than on the wire — the wire says *that* two blocks are connected, the mapping says *which* port feeds which.

**Parameters.** Typed editors appear per parameter: text fields, number fields, dropdowns for fixed choices, text areas, and code editors for blocks like Script Vault. Sensitive parameters are drawn with a muted background so credentials are visually separate from ordinary settings. Values you change are written to the node immediately.

With nothing selected, the tab reads *Select a node to configure* and shows a hint instead of a form.

### Step 6 — Wire the blocks together

Each card has input handles on its left edge and output handles on its right, labelled with port names. Drag from an output handle to an input handle on another block to create a connection. A drag that lands nowhere is simply cancelled; a connection that would duplicate an existing one, or that starts and ends on the same node, is refused.

Choose handle pairs that make sense: `Message → Message` for a prompt, `completion → Prompt` to feed an LLM's answer into an orchestrator.

The direction of the arrow is the direction of data flow, and it is what auto layout and the run trace read.

**Attaching tools to an agent.** When a *Task Orchestrator* or similar agent node is selected, the **Tools** tab lists every tool block on the canvas with **Attach** / **Detach** buttons. Attaching writes the same kind of connection as dragging would, but picks the first output-to-input pair for you — a faster way to hand a tool to an agent.

### Step 7 — Arrange the canvas

- **Pan** by dragging empty canvas; **zoom** with the wheel; the bottom-left cluster shows the zoom percentage with `−` / `+`.
- **Fit** frames the whole graph.
- Drag node cards to move them. A drag is one undoable step.
- **⋯** on that same cluster opens the canvas menu: *Auto layout*, *Disable selected block*, *Group selection*, *Ungroup*, *Expand all*, *Collapse all*, *Snap to grid*.

For a first pass, place blocks roughly and then run **Auto layout** (see [Additions](#auto-layout)) — it derives neat columns from the connections rather than your guesswork.

### Step 8 — Run the agent

The **Run Control** bar sits under the canvas, and one button does both the testing and the running:

1. The status chip reads **Idle** before anything runs.
2. **Run simulation** first has the Rust validator check the graph: exactly one trigger, no cycles, no dangling wires, matching port types, and every required input connected.
3. **Errors block the run.** Each one is listed under the button with the block it concerns, and those blocks are marked on the canvas too. Nothing executes, so a broken graph never reports as a failed run. **Warnings** (such as a wire whose port types could not be resolved) are listed in amber and do not stop it.
4. If the graph passes, the run starts: the chip switches to **Running**, then reports **Succeeded** or **Failed**.
5. A summary line reports how many blocks ran, or which block failed and why. **Clear** removes the painting and the report.

The canvas is painted from the engine's own per-block results: each card carries a badge naming its state, borders take the matching colour, and wires are recoloured along the path the run took. The block that failed is red and so is the wire feeding it; blocks the run never reached are muted as skipped. Select any block to see its **Last simulation** status, output and error in the **Node** tab.

> This is a **simulation**: each block's runtime returns a placeholder, so no model or tool is called, and the run is not saved. Blocks you disabled are left out of the graph entirely — nothing downstream of them runs. See [Known limits](#known-limits).

### Step 9 — Read the result and inspect data

- **On the canvas:** green succeeded nodes, red failed nodes, muted skipped nodes, and edges that match. **Clear** returns the canvas to its normal colours.
- **Node tab:** select a block after a run to see its **Last simulation** panel — status, the output the engine returned (as JSON), any error, token counts when the runtime reports them, and a **Pin output** control that keeps that value for the block.
- **Node tab:** the *Last simulation* panel also has **Pin output**, so the value the run produced can be kept for that block.
- **Pins tab:** lists the values pinned to node/port pairs for this agent, with a **Refresh** button and an **Unpin** action per pin. Pinning is how you keep a known-good value around while iterating.

### Step 10 — Save and export your work

- **Oppy plan versions:** in Oppy mode, the plan pane has a version bar. Name a version and **Save Version** to snapshot the plan; saved versions can be restored, and two versions can be compared side by side.
  **Save Version stores the version in the database first; the JSON file is an optional copy offered afterwards.** If the version cannot be stored, no file dialog appears. Cancelling the file dialog keeps the version saved — nothing is lost. If the copy cannot be written, the message says the version was saved but the copy failed, so you never have to guess whether the history entry survived.
- **Export an agent:** **Export** on an agent row downloads the agent's JSON. **⋯ → Import Agent** reads such a file back in.
- **Canvas graphs:** not saved yet, and **Export** covers an agent's stored plan rather than the canvas graph (see [Known limits](#known-limits)). Before you close the app, copy out anything on the canvas you want to keep.

### The Oppy path (the chat-driven alternative)

1. Choose **Oppy** in the top bar.
2. With no agent open, the library fills the left pane. Pick an agent or create one.
3. Describe what the agent should do. Oppy interviews you — the subtitle tracks the phase (*Understanding goal*, *Building plan*, *Ready to edit*).
4. Press **Build Agent** when you have said enough. Oppy returns a structured plan.
5. The right pane shows the plan: goal, steps (with their inputs and approval requirements), tools, knowledge sources, triggers, outputs. Edit any field inline; edits are saved to the agent.
6. **Save Version** to snapshot, **Restore** to roll back, **Compare** to diff against an earlier version.
7. If a build fails, the header shows *Build issue* with a **Retry** button.

---

## Additions to the app

Everything below is a real, working part of Opifex that the main workflow does not require. Each entry says what it does, how to reach it, and when it earns its keep.

### Undo and redo

**Where:** the ↶ / ↷ buttons in the canvas control cluster, or `Ctrl/Cmd+Z` (undo) and `Ctrl/Cmd+Shift+Z` or `Ctrl/Cmd+Y` (redo).

Every structural change is recorded: adding and removing nodes, editing parameters, adding and removing connections, expanding and collapsing. A node drag is recorded as a single step, and a drag that never moved the node records nothing. History holds the last 100 steps, per session.

**When:** after a mis-drop, a wrong connection, or a parameter you regret. Undo also covers the *Auto layout* action, so a layout you dislike is one keystroke from being gone.

Text fields keep their own undo: while you are typing in an input, `Ctrl/Cmd+Z` edits the text rather than the graph.

### Find in graph

**Where:** the **Find** button in the canvas control cluster, or `Ctrl/Cmd+F`.

Type part of a block name. Matching cards are outlined in amber, the field shows `n/total` for the number of matches, `Enter` steps to the next match and selects it (so the inspector follows), and `Escape` closes the search and clears the highlights.

**When:** the graph has grown past a screenful and you know *what* you are looking for but not where it went.

### Auto layout

**Where:** **⋯ → Auto layout**.

Arranges the whole graph into columns by dependency: a block sits one column to the right of its furthest-back upstream neighbour, and blocks in the same column are stacked in order. Nodes caught in a cycle are parked in a trailing column instead of being silently dropped. The view refits afterwards, and the whole rearrangement is one undo step.

**When:** after a burst of dropping blocks, or when a graph inherited from elsewhere is a pile.

### Grouping

**Where:** shift-click two or more cards to extend the selection, then press `G`; **⋯ → Group selection** does the same. `Shift+G` or **⋯ → Ungroup** removes the group.

A group draws a dashed, labelled box behind its members (`Group 1 · 2` for a group of two). Boxes follow the cards as you drag, pan and zoom, because they are positioned from the measured size of their contents.

**When:** a graph has natural clusters — a research leg, a formatting leg — and you want the shape of the design to show it.

Groups are visual and session-scoped: they do not move their members as a unit, do not nest, and are not saved.

### Disable a block for a run

**Where:** select a card and press `B`, or **⋯ → Disable selected block** (the menu item flips to *Enable selected block* when the node is already off).

A disabled card is drawn dashed and muted with a small `off` badge, and it is left out of the graph when you run: nothing downstream of it executes, and it is painted as skipped. Nothing is deleted, so the block's parameters survive.

**When:** debugging. Switch off the leg you suspect and run the rest, rather than deleting work to test a hypothesis.

This flag lives on the canvas, not in the graph document — see [Known limits](#known-limits).

### Rail toggles and themes

**Where:** **Palette** and **Inspector** in the canvas toolbar; **⋯ → Switch to Light/Dark Mode**.

Both rails can be hidden to give the canvas the full width — the toggle stays lit to show the rail is on. The theme choice is remembered between launches. On narrow windows the rails float over the canvas instead of squeezing it, because a fixed 320 px palette plus a 340 px inspector leaves almost nothing in a default-sized window.

### Attached tools (Tools tab)

**Where:** select an agent node → **Tools** tab.

Lists every tool block on the canvas, with an *N active* count, and an **Attach** / **Detach** toggle per tool. Attaching creates the connection for you.

**When:** you want to hand several tools to an orchestrator without hunting for small handles.

### Pins (Pins tab)

**Where:** the **Pins** tab.

Shows the values pinned to nodes for the current agent, each with its timestamp, a formatted value, and **Unpin**. **Refresh** reloads the list.

**Creating a pin:** run the graph, select the block in the canvas, and press **Pin output** in the **Node** tab's *Last simulation* panel. A simulation produces one value per node, so a node has one pin: pinning the same node again replaces that value rather than adding a second row. The pin belongs to the open agent, so it survives a restart; with no agent open the button is disabled.

**When:** you are iterating on one leg of a graph and want a stable input to stand in for a real one.

### Skills (Skills tab)

**Where:** the **Skills** tab → **+ Add Skill**.

A skill is a named instruction set attached to one or more agents. Give it a name, description, a kind (*Create With AI*, *Upload Files*, *Write Instructions*, *Add Existing*), whether AI editing is allowed, and its instructions. Existing skills show their kind, AI-editing state, instructions and the agents they are attached to, with a **Delete** action.

**When:** several agents should share the same house style or procedure, instead of repeating it in each prompt.

### Knowledge sources (Knowledge tab)

**Where:** the **Knowledge** tab → **+ Add Source**.

Records where an agent's grounding comes from: a name, a provider (Notion, Google Drive, Slack, a wiki — free text), one or more source IDs, and whether citations are enabled. Sources list with their provider and citation state, and can be deleted.

**When:** an agent's answers must be traceable to documents rather than to the model's memory.

### Triggers (Triggers tab)

**Where:** the **Triggers** tab → **+ Add Trigger**.

Records how an agent starts: *App Trigger*, *Webhook*, *Scheduled*, *One-Time* or *Create With AI*, with a JSON config blob, and an **AI Managed** switch meaning the agent may create or edit this trigger itself during a task. Triggers list with their kind, management mode and config, and can be deleted.

**When:** an agent runs on its own schedule or from an external event rather than because someone pressed Run.

### The model selector and Pull

**Where:** the **Model** dropdown in the top bar.

Lists the models Ollama reports, with sizes. Choosing one makes it the default for new agents and conversations. **Pull** opens a small dialog for a model name (the **Pull new model…** entry in the dropdown opens the same dialog, and **Cancel** closes it without downloading) and asks Ollama to download it; the dropdown is disabled with a *Pulling model…* indicator until it finishes.

**When:** you are trying a smaller model for speed, or a larger one for a task that needs it.

### API keys

**Where:** **⋯ → API Keys**.

Separate fields for OpenAI and Anthropic keys, each with its own **Save**. Keys are stored in the app's local settings and are never shown back in full after saving.

### Import and export

- **Export** on any of *Your Agents* downloads its JSON specification.
- **⋯ → Import Agent** reads a JSON file and creates an agent from it, then opens it.

Use this to move an agent between machines or to keep a copy under version control.

### Theme and workspace state

The theme persists via local storage. Conversations and their messages are saved to the local database as you chat, and opening an agent reopens its most recent conversation — messages, plan cards and the plan in the plan pane — so quitting the app no longer loses the conversation. A conversation that ends with a plan reopens in plan mode, ready to keep editing; **New Chat** starts a fresh one, and it becomes the one reopened next time. The agent data itself lives in the same local database.

### Developer additions (present in the repository, not yet in the UI)

These exist in the Rust crates and are exercised by their own tests, but no button reaches them yet:

- **Graph validator** (`crates/opifex-core/src/validator.rs`) — checks for a missing trigger, multiple triggers, cycles, dangling edges, port-type mismatches, unknown ports and unconnected required inputs.
- **LangGraph exporter** (`crates/opifex-export/src/langgraph.rs`) — emits Python for a graph, reporting unsupported nodes rather than dropping them silently.
- **Headless CLI** (`crates/opifex-cli`) — `export <graph> <target>` and a docs command.
- **Script sandbox** (`crates/opifex-sandbox`) — a JSON-lines runner that evaluates a script against an `input` value.

Treat them as the wiring points for automation, not as finished features of the app.

---

## Keyboard shortcuts

| Shortcut | Where | Action |
| --- | --- | --- |
| `Ctrl/Cmd + N` | Anywhere | Open the New Agent dialog |
| `Ctrl/Cmd + Z` | Canvas | Undo |
| `Ctrl/Cmd + Shift + Z`, `Ctrl/Cmd + Y` | Canvas | Redo |
| `Ctrl/Cmd + F` | Canvas | Open find-in-graph |
| `Enter` | Find field | Next match |
| `Escape` | Find field | Close find |
| `Shift + click` | Canvas | Add a card to the selection |
| `G` | Canvas | Group the selection |
| `Shift + G` | Canvas | Ungroup the selected card's group |
| `B` | Canvas | Disable / enable the selected block |
| `Enter` | Oppy chat box | Send the message |
| `Shift + Enter` | Oppy chat box | New line |
| Drag / wheel | Canvas | Pan / zoom |

Single-key canvas shortcuts (`B`, `G`) are ignored while you are typing in a field, so they will not fire in the middle of a prompt.

---

## Block reference

| Block | Category | Kind | In | Out | Parameters |
| --- | --- | --- | --- | --- | --- |
| **Entry Point** | Triggers | trigger | — | Message, Payload | — |
| **Prompt Weaver** | LLM | llm | Message, System | Completion | Model (default `llama3.2`), Temperature (default `0.7`) |
| **Task Orchestrator** | Agents | agent | Prompt, Tools | Answer, Trace | Max Iterations (default `8`) |
| **Web Courier** | Tools | tool | URL, Body, Headers | Response, Tool | Method (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`) |
| **Logic Gate** | Control Flow | control | Value | True, False | Condition (default `{{ input.count > 5 }}`) |
| **Stream Merger** | Control Flow | control | Inputs | Merged | — |
| **Script Vault** | Utilities | utility | Input | Output, Tool | Code |
| **Result Terminal** | Outputs | output | Message | — | — |

Rules of thumb: exactly one Entry Point per graph; terminal outputs end a chain; a tool block's `Tool` output is what the Tools tab attaches to an agent.

---

## What is saved, and where

| Thing | Where it lives | Survives a restart? |
| --- | --- | --- |
| Agents (name, description, spec, model) | SQLite in the OS app-data folder (`opifex.db`) | Yes |
| Conversations and messages | Same database | Yes |
| Plan versions | Same database | Yes |
| Installed templates, template sources | Same database | Yes |
| Pins | Same database | Yes |
| Skills, knowledge sources, triggers | Same database (`skills`, `knowledge_sources`, `triggers`) | Yes |
| Default model, provider, API keys | Same database (`settings`) | Yes |
| Theme | Browser local storage | Yes |
| **Canvas graph (blocks, wires, positions)** | Frontend store, in memory | **No** |
| Undo history, disabled blocks, groups, run painting | Frontend store, in memory | **No** |

Database location:

- **Windows:** `%APPDATA%\Opifex\opifex.db`
- **macOS:** `~/Library/Application Support/Opifex/opifex.db`
- **Linux:** `~/.local/share/Opifex/opifex.db`

---

## Troubleshooting

| Symptom | Likely cause | What to do |
| --- | --- | --- |
| Model dropdown is empty | Ollama is not running, or no models are pulled | Start Ollama, then **Pull** a model (e.g. `llama3.2`). |
| **Pull** spins for a long time | Large model on a slow connection | Wait it out; the dropdown stays disabled until Ollama reports completion. |
| **Run simulation** is disabled | The canvas has no blocks | Drag blocks onto the canvas; a new canvas starts with the Entry Point only. |
| The run is blocked with `NO_TRIGGER`, `UNCONNECTED_INPUT` or `CYCLE_DETECTED` | The validator found a graph that cannot run | Fix what the list names — the block is marked on the canvas too. Amber warnings do not block. |
| Simulation says it needs the desktop app | You are in a browser tab, where the Rust engine is unavailable | Use the desktop app (`cargo tauri dev` or the built binary). |
| A run fails at one block | That block's runtime rejected it (an unknown block type, for example) | The failing block and the wire into it are red; the summary names the block. |
| Canvas is empty except the trigger | A new canvas always seeds the trigger; nothing else is added | Drag blocks from the palette. |
| Nothing happens when dragging a block | The palette rail is hidden, or the drop landed outside the pane | Re-show **Palette**; drop inside the canvas. |
| A connection refuses to form | Duplicate of an existing connection, or same-node loop | Reuse the existing wire, or reverse the direction. |
| Search shows `0/0` | No block name contains the text | Try a shorter fragment; search matches block names only. |
| Auto layout looks odd | Cycles are parked in a final column, and disconnected clusters align by depth | Check the wires; a stray edge changes the columns. |
| Red strip under the top bar | A backend call failed; the strip shows its message | Fix the cause, then retry the action. |
| Agent features look missing in a browser tab | `npm run dev` runs without the Tauri backend | Use the desktop app (`cargo tauri dev` or the built binary). |
| Graph is gone after restarting | Canvas graphs are not persisted yet | See [Known limits](#known-limits); export or rebuild the graph. |

---

## Known limits

These are current, deliberate boundaries rather than bugs to work around silently. They are listed so you know which parts of your work the app is keeping for you.

1. **The canvas graph is session-only.** There is no save or load for a canvas graph, and the graph is not attached to the agent you selected. Closing the app loses the blocks, wires, positions, undo history, disabled flags and groups. Agents, plan versions, pins and the configuration tabs *are* saved.
2. **Runs are simulations, not executions.** The canvas graph is sent to the engine in mock mode: every block runtime returns a placeholder, no model or tool is called, and the run is not recorded in the database. Runs therefore tell you the graph is wired and in what order it would execute, not what a model would say.
3. **Validation runs when you press Run simulation.** That button validates first and blocks on errors, and the named blocks are marked, but nothing validates as you edit or before closing the app.
4. **Disabled blocks are honoured only by simulation.** The flag is canvas state: it is applied when the graph is sent for a run, and it is lost when the app closes.
5. **Groups are visual.** They do not move their members together, cannot nest, and are not saved. Selection for grouping is shift-click only.
6. **Several backend features have no screen yet.** Connectors, subagents, abilities, channels, evaluations, reflections, artifacts, instruction changes, setup steps and messaging modes all have Tauri commands and database support, but no UI. The connector manager component exists without being mounted anywhere.
7. **Pins can be read and removed, not created,** from the UI.
8. **Provider choice has a setting but no control.** The provider is stored and read at startup; the top bar exposes the model list, not a provider switch.
9. **The template marketplace needs a reachable source.** Adding a source URL that serves no catalogue produces an empty marketplace, not an error you can act on from the panel.
---

## Glossary

- **Agent** — a saved configuration: name, description, plan or graph, and model.
- **Block** — a reusable unit with typed input and output ports and its own parameters. Blocks are what the palette offers.
- **Node** — one block placed on the canvas, with a position and parameter values.
- **Port** — a typed connection point; inputs on the left of a card, outputs on the right.
- **Edge / connection** — a wire from an output port to an input port, carrying data downstream.
- **Input mapping** — the node-level setting that says which upstream port feeds a given input.
- **Graph** — nodes plus edges; the canvas document.
- **Plan** — the structured description Oppy produces: goal, steps, tools, knowledge sources, triggers, outputs.
- **Run** — one execution of a graph, with a status of Running, Succeeded, Failed or Cancelled.
- **Simulation** — the only run mode today: the graph is validated and walked by the engine, and each block's runtime returns a placeholder instead of calling a model.
- **Pin** — a stored value for a node/port pair, kept for repeated experiments.
- **Skill** — reusable instructions attached to one or more agents.
- **Knowledge source** — an external provider and document IDs an agent may ground its answers in.
- **Trigger** — how an agent starts: app, webhook, schedule, one-time, or AI-managed.
- **Group** — a labelled box drawn around selected cards, for visual organisation.
