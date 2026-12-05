# Opifex — end-to-end QA plan

> Working document, **not tracked by Git**. Delete it or move it into the repo deliberately before a release commit.

| | |
| --- | --- |
| Build under test | `feature/v2.0.0-block-studio`, from `5885845` |
| App | Desktop (Tauri 2 + Vue 3) and, for shell-only checks, the browser dev server |
| Date written | 5 Dec 2026 |
| Scope | Every screen and command that is reachable from the UI, plus the documented limits that must behave as described |

Read [USER_GUIDE.md](USER_GUIDE.md) alongside this plan; it defines the intended behaviour each case checks. When this plan and the app disagree, the guide is the specification and the disagreement is a defect (or a guide bug — log which).

---

## 1. Areas covered

| Suite | Area | Cases |
| --- | --- | --- |
| A | Launch, top bar, theme, workspaces, rails | A1–A7 |
| B | Canvas authoring: palette, wiring, inspector, undo, find, layout, groups, disable, zoom | B1–B14 |
| C | Validation and simulation (the Run flow) | C1–C13 |
| D | Agent library, persistence, import/export | D1–D9 |
| E | Inspector configuration tabs: tools, connectors, pins, skills, knowledge, triggers | E1–E12 |
| F | Oppy chat, plan editing, plan versions | F1–F7 |
| G | Models, Pull, API keys, settings | G1–G6 |
| H | Template marketplace | H1–H6 |
| I | Failure handling, browser mode, window sizes, database | I1–I7 |
| J | Engineering gates (tests, build) | J1–J12 |

The Rust-only surfaces (headless CLI, LangGraph exporter, script sandbox) have no screen. They are covered by J1 and are **out of scope** for manual UI testing; see §6.

---

## 2. Environment and fixtures

### 2.1 Running the app under test

```bash
# desktop, development
npm ci
npm run tauri dev          # or: npx tauri dev

# desktop, release build
npm run build && npm run tauri build

# browser only (shell checks; no backend)
npm run dev                # http://localhost:5173 by default (`server.port` in vite.config)
```

Prerequisites: Rust toolchain with GTK/WebKit dev packages (Linux), Node 20+, and — for suites F and G — a running Ollama. Logs: the terminal that started the app; Rust panics and SQL errors surface there.

### 2.2 Browser mode: what it can and cannot do

Use a browser tab only for A2–A6, B*, and the visual half of C4. There is no backend, so agents, models, templates and every `invoke` fail. Expected browser behaviour: an info line in the console (`Tauri backend unavailable`), an empty library, and Run reporting that simulation needs the desktop app. **Any unhandled exception, blank screen or red strip on load in browser mode is a defect.**

### 2.3 Reset to a clean state

Quit the app first, then move the database aside. Re-running the migration on next launch recreates an empty database.

```bash
# Linux
mv ~/.local/share/Opifex/opifex.db ~/.local/share/Opifex/opifex.db.bak
# macOS
mv "$HOME/Library/Application Support/Opifex/opifex.db" "$HOME/Library/Application Support/Opifex/opifex.db.bak"
# Windows (cmd)
ren "%APPDATA%\Opifex\opifex.db" opifex.db.bak
```

To restore instead: quit, delete the fresh `opifex.db`, rename the `.bak` back.

Theme lives in local storage, not the database. To test first-launch defaults, also clear site data for the app origin (`tauri://localhost` in the packaged app).

### 2.4 Fixtures

| Fixture | Where | Used by |
| --- | --- | --- |
| Local template catalogue | Appendix A, served on `:8099` | H*, WF-3 |
| Agent import document | Appendix A-2 (or a real export from D5) | D6, WF-2 |
| Ollama with at least one small model (`llama3.2:1b`) | host service | G1–G3, F1–F2, WF-6 |
| Backup of a populated `opifex.db` | your own baseline | WF-7 |

### 2.5 Severity and exit criteria

| Severity | Meaning | Examples |
| --- | --- | --- |
| S1 | Data loss, crash, or a screen that cannot be used | agent lost after restart, panic on Run |
| S2 | A documented feature does not work | Run never leaves Idle, export writes an empty file |
| S3 | Wrong but recoverable state or copy | chip says Failed after a blocked run, badge colour wrong |
| S4 | Cosmetic | misaligned group box |

Release gate: no open S1/S2, no S3 in suites C or D, and every case in §3 either Pass or explicitly deferred with a reason.

---

## 3. Test suites

### A. Launch and shell

| ID | Steps | Expected |
| --- | --- | --- |
| A1 | Launch the packaged app on a clean database, then relaunch twice | Window opens at a sane size; canvas workspace; no red strip; **Your Agents** empty; **Starters** lists the five embedded seeds (customer support, research, RAG knowledge, code review, content writer) — they are inserted by the Rust setup before the window loads. After each relaunch the same five remain, with the same ids: no duplicates |
| A2 | ⋯ → **Switch to Light Mode**, quit, relaunch | Light theme before and after restart; menu item flips back to *Switch to Dark Mode* |
| A3 | Canvas toolbar → hide **Palette**, then **Inspector** | Canvas takes the full width, toggles stay lit/unlit correctly, blocks and inspector are still reachable after re-showing |
| A4 | Narrow the window below ~1100 px | Rails float over the canvas instead of squeezing it; nothing overlaps illegibly |
| A5 | Click **Oppy** in the top bar, then **Canvas** | Workspace switches; each keeps its own layout; the top bar shows the active mode |
| A6 | Model dropdown with Ollama stopped, then started | Disabled/empty with a reason while Ollama is down; model list with sizes once it is up |
| A7 | Trigger a backend error (see I1) | Red strip under the top bar with the backend message; dismissable or cleared by the next successful call |

### B. Canvas authoring

| ID | Steps | Expected |
| --- | --- | --- |
| B1 | Open a fresh canvas | Exactly one **Entry Point** card, selected or not (record); palette and inspector both visible |
| B2 | Drag **Prompt Weaver** from the palette onto the canvas | Card lands where dropped, not at 0,0; a node is not created if you drop outside the pane |
| B3 | Connect Entry Point `Message` → Prompt Weaver `Message` | Wire forms, arrowhead at the target, edge count in the graph store is 1 |
| B4 | Try a duplicate wire, then a self-loop (output back to same card's input) | Duplicate and self-loop are refused with no console error |
| B5 | Select Prompt Weaver → **Node** tab | Parameters (Model, Temperature) editable; input mapping lists `Message`/`System`; editing Temperature updates the card and is undoable |
| B6 | `Ctrl/Cmd+Z` after several edits, then redo via button and via `Ctrl/Cmd+Y` | Each structural change steps back and forward one at a time; a node drag is one step; typing undo in a field edits the text, not the graph |
| B7 | Make 100+ edits, then undo as far as possible | History stops at the oldest retained step without error (documented depth: 100) |
| B8 | `Ctrl/Cmd+F`, type `prompt`, `Enter`, `Escape` | Matches outlined amber, field shows `n/total`, Enter selects the next match and the inspector follows, Escape clears highlights |
| B9 | Search for a string that matches nothing | `0/0`; no error, no highlight |
| B10 | Select two cards with shift-click, press `G`; drag one member; press `Shift+G` | Dashed labelled box (`Group 1 · 2`) follows members on drag/pan/zoom; ungroup removes it; members never move as a unit |
| B11 | Select a card, press `B`, run a simulation (suite C), press `B` again | Dashed muted card with `off` badge while disabled; re-enabling restores its normal look; the key is ignored while a text field has focus |
| B12 | ⋯ → **Auto layout** on a messy 8-node graph, then undo | Columns follow dependencies, cycles parked in a trailing column, view refits, one undo restores the previous layout |
| B13 | Delete a card that has wires | Card and its wires go together; undo restores both |
| B14 | Zoom with the wheel, pan by dragging the pane, fit to view, toggle snap-to-grid | No node jumps to a new position unexpectedly; fit frames the whole graph |

### C. Validation and simulation

Run every case in the desktop app (browser mode only supplies C13).

| ID | Steps | Expected |
| --- | --- | --- |
| C1 | Entry Point → Prompt Weaver → Result Terminal, then **Run simulation** | Chip: Idle → Running → Succeeded. Summary counts every block (`3 of 3 nodes simulated`). Cards carry `succeeded` badges, wires recolour along the executed path, palette/inspector untouched |
| C2 | Select Prompt Weaver after C1 | **Node** tab shows **Last simulation**: status, output JSON, no error, token counts when reported |
| C3 | Press **Clear** | Painting, badges, wire colours and the Last-simulation panel return to normal; chip back to Idle |
| C4 | Delete the Entry Point, then Run | Blocked: `NO_TRIGGER · …` in the list, nothing executes, chip does **not** read Failed, and the graph is not marked as a failed run |
| C5 | Add a second Entry Point (Triggers category), then Run | `MULTIPLE_TRIGGERS` reported (if the palette refuses a second trigger, record that as a finding and mark this case deferred) |
| C6 | Connect Prompt Weaver `Completion` → its own `System` input (or two nodes wired both ways), then Run | `CYCLE_DETECTED`, run blocked, no partial execution |
| C7 | Drop a **Web Courier** and leave its `URL` input unwired, then Run | `UNCONNECTED_INPUT · Web Courier`; the block is named in the list *and* marked on the canvas; nothing runs |
| C8 | Wire an incompatible pair (e.g. Logic Gate `False` → Result Terminal `Message` if types differ) and Run | If the types are incompatible: `TYPE_MISMATCH` blocks. If the ports cannot be resolved: amber **warning** and the run proceeds. Record which happened and whether the severity feels right |
| C9 | Fix each error in C4–C8 one at a time without pressing Clear | The error list shrinks to match reality on the next Run; a previously red graph runs green after the fix |
| C10 | Disable a block that sits mid-chain, then Run | The disabled block is excluded from what the engine receives, is painted `skipped`, and nothing downstream of it executes |
| C11 | Restart the app after a run | Canvas is empty (documented limit); nothing about the run is stored; the agent row still exists |
| C12 | Run the same graph twice in a row | Second run repaints cleanly with no stale badges from the first |
| C13 | Run in a browser tab | A visible message that simulation needs the desktop app; no uncaught promise rejection, no red strip |
| C14 | Node-failure path (engine-level) | Not reachable from the palette, because every palette block has a mock runtime. Verify with J3 (`test_simulate_graph_reports_failed_node`) and record that the UI path is unreachable |

### D. Agent library, persistence, import/export

| ID | Steps | Expected |
| --- | --- | --- |
| D1 | `Ctrl/Cmd+N`, enter name + description, **Create Agent** | Agent appears in **Your Agents** and opens; empty inputs are refused or create a sensibly named agent (record) |
| D2 | Rename via the row action | New name in the list and in the top bar immediately; survives restart |
| D3 | Duplicate | A copy with a distinct name; editing the copy leaves the original untouched |
| D4 | Delete (confirm dialog) | Row disappears, open agent closes or falls back to the library, and the row does not return after restart |
| D5 | Export an agent from its row (not only the open one), then cancel the dialog, then export again to a path | A save dialog opens suggesting `<agent name>.json`; cancelling writes nothing and shows no error; confirming writes a file that parses as the agent document (name, description, skill/plan, model). Exporting a row other than the open agent exports that row's agent |
| D6 | ⋯ → **Import Agent** with Appendix A-2, then with a truncated file, then with `specJson.goal` empty | The good file creates and opens an agent; each bad file shows an error and creates nothing. The document must be agent-shaped and camelCase (`specJson`, `isStarter`, `createdAt`), with a non-empty `specJson.goal` and a `specJson.steps` field |
| D7 | Quit and relaunch | Agents, conversations, plan versions, templates, pins, skills, knowledge sources, triggers, settings all survive (Appendix B) |
| D8 | Open two agents in sequence, then restart | The last opened agent is restored, or the library is shown — record which; no mixed state between the two agents |
| D9 | Delete the database, relaunch | Migrations run cleanly; the app is usable with an empty library |

### E. Inspector configuration tabs

Select an agent or a node first; all tabs operate on the open agent.

| ID | Steps | Expected |
| --- | --- | --- |
| E1 | **Tools** tab with two tool blocks on the canvas | Both listed with an `N active` count; **Attach** creates the connection (visible on the canvas), **Detach** removes it, count updates |
| E2 | Run a graph, select a block → **Node** tab → **Pin output**; open **Pins**; run again, pin the same block and then another block; **Unpin** one | *Last simulation* offers **Pin output** with no port to choose, because a node has one simulated value; each pin appears under **Pins** as the node id with its timestamp and the parsed value; pinning the same node again replaces its value instead of adding a second row; **Unpin** removes one row and it stays gone after restart; with no agent open **Pin** is disabled; a failed pin shows its message in the Node tab |
| E3 | **Skills** → **+ Add Skill**, each `kind`, AI-editing on/off, instructions; then **Delete** | Row lists name, kind, AI state, instructions, attached agents; delete removes it from the list and the `skills` table |
| E4 | **Knowledge** → **+ Add Source** with provider `Notion`, several source IDs, citations on | Row shows provider and citation state; IDs round-trip; delete removes it |
| E5 | **Triggers** → **+ Add Trigger** of each kind, valid and invalid JSON config, **AI Managed** toggled | Valid config saves and displays; invalid JSON is rejected with a message instead of saving garbage; the AI-managed flag persists |
| E6 | Create one of each of E3–E5, then restart | All persist and reload under the right agent |
| E7 | Switch agents | Each tab shows that agent's rows only — no bleed between agents |
| E8 | Delete an agent that owns skills/knowledge/triggers | No orphan rows left visible in any agent (check Appendix B) |
| E9 | Save a layout where a tab's list is long | List scrolls inside the rail; the canvas is not pushed or overlapped |
| E10 | Cause a config save to fail (I1) | Error message; the dialog stays open; no half-written row appears after restart |
| E11 | **Connectors** tab with no agent open, then with an agent open; **+ Add Connector** with a name, category, account selection and preset | Without an agent the tab says an agent is needed and offers no **Grant**; with one, **+ Add Connector** is shown. Saving lists the connector with its account and preset, and the row is still there after restart |
| E12 | **Grant** a connector, check the write tool `gmail.send_email` and the read tool `gmail.list_messages` under *Ask for writes/deletes*, then **Revoke** | The check reads *Allowed* for the read tool and *Requires approval* for the write one; `agent_grants` holds the grant with `kind = 'connector'` (Appendix B); **Revoke** removes it and leaves the connector in the list |

### F. Oppy chat and plan

| ID | Steps | Expected |
| --- | --- | --- |
| F1 | Switch to **Oppy** with no agent open | Library fills the left pane and Oppy asks you to pick or create an agent |
| F2 | With an agent open, describe a goal; watch the subtitle; use `Shift+Enter` then `Enter` | Subtitle moves through *Understanding goal* → *Building plan* → *Ready to edit*; Shift+Enter inserts a newline; Enter sends; the reply streams into the pane |
| F3 | Press **Build Agent** | A structured plan appears: goal, steps (inputs, approval), tools, knowledge sources, triggers, outputs |
| F4 | Edit a step title, an output and a trigger inline, then reopen the agent | Edits are persisted to the agent; nothing reverts |
| F5 | **Save Version** (name it), edit the plan, save a second version, **Compare**, then **Restore** the first | Both versions listed; compare shows the differences; restore replaces the current plan and the change is visible after reopening |
| F6 | Force a build failure (stop Ollama mid-build or use an invalid model), then **Retry** | Header shows *Build issue* with Retry; retry recovers once the cause is fixed; no partial plan is written |
| F7 | Quit and relaunch, then reopen the agent | The newest conversation's messages come back in order (plan cards included), the plan from the last turn is in the plan pane, and the next turn appends to that same conversation; versions are still listed |

### G. Models, Pull and API keys

| ID | Steps | Expected |
| --- | --- | --- |
| G1 | Open the model dropdown with Ollama running | Models with sizes; the current choice is marked |
| G2 | Press **Pull** (or choose **Pull new model…**) | An in-app dialog asks for a model name (no browser prompt). Enter `llama3.2:1b` and confirm: dropdown disabled with *Pulling model…* until done, then the model appears and is selectable. **Cancel** closes the dialog and pulls nothing; a blank name is refused in the dialog with *Model name must not be empty*; choosing **Pull new model…** opens this dialog and does not change the default model |
| G3 | Pull a nonsense name (`not-a-model`) | The failure surfaces (red strip or inline message); the dropdown is usable again; no stuck spinner |
| G4 | ⋯ → **API Keys**: save an OpenAI and an Anthropic key, reopen the dialog | Fields show masked values, never the full key; reopening after restart still shows them masked |
| G5 | Change the default model, restart | The chosen model is still the default for new agents/conversations |
| G6 | Try to change the provider from the UI | No control exists (documented limit §6.8) — confirm the stored provider is still respected, and log the absence as expected |

### H. Template marketplace

Serve the fixture from Appendix A first.

| ID | Steps | Expected |
| --- | --- | --- |
| H1 | **Add Template Source**: name `QA Catalog`, URL `http://127.0.0.1:8099/catalog.json` | Source is listed and selected; persists across restart |
| H2 | Load the source | Both fixture entries listed with name, version, author, description |
| H3 | **Install** the valid entry | Button becomes **Installed**; a new agent appears in the library with the template's plan and model; row recorded in *Installed Templates* |
| H4 | Install the same entry again | Button is disabled (*Installed*); a second copy is not created |
| H5 | Point a source at `http://127.0.0.1:8099/missing.json`, then at `/bad.json` | 404 → error naming the status; malformed JSON → error naming the parse failure; neither leaves the panel in a broken state |
| H6 | Install the entry whose `goal` is empty | Rejected with the validation message; no agent is created |

### I. Cross-cutting

| ID | Steps | Expected |
| --- | --- | --- |
| I1 | Stop Ollama, then use a backend-dependent action (model list, plan build, config save) | Red strip with the backend's message; the UI stays usable; the action can be retried |
| I2 | Watch the console through suites A–H | No uncaught exceptions, no Vue warnings about missing props/keys, no "Maximum recursive updates" |
| I3 | Resize from 1440 px to 900 px with the inspector open | Rails float, content stays readable, no horizontal scrollbar on the app shell |
| I4 | Run the same pass in browser mode | Only the documented browser degradations appear (§2.2); canvas features that need no backend keep working |
| I5 | Inspect the database after the full pass (Appendix B) | Row counts match what the UI shows; the three config tables have the rows you created |
| I6 | Kill the app during a save (task manager), relaunch | Database is not corrupted: the app opens and the affected row is either fully there or absent |
| I7 | Check window controls: minimise, maximise, close, reopen | No orphan process, no blank window, state reloads from the database |

### J. Engineering gates

| ID | Command | Expected |
| --- | --- | --- |
| J1 | `cargo test` (workspace) | All Rust tests pass, including the graph-validator, engine simulation and migration tests |
| J2 | `cargo test -p opifex-engine` | 8 tests pass, including the canvas-payload contract test (the exact JSON the frontend sends) |
| J3 | `cargo test --manifest-path src-tauri/Cargo.toml --lib simulation_ipc` | 1 test passes: `simulate_agent_graph` over Tauri's mock IPC returns the success report and refuses a graph with no trigger (`NO_TRIGGER`) |
| J4 | `cargo test --manifest-path src-tauri/Cargo.toml --lib starter_seed` | 1 test passes: the five starters are inserted once and a relaunch adds no second set |
| J5 | `cargo test --manifest-path src-tauri/Cargo.toml --lib export_import_roundtrip` | 1 test passes: the document `export_agent` returns imports again with a new id |
| J6 | `cargo test --manifest-path src-tauri/Cargo.toml --lib row_actions` | 1 test passes: `rename_agent` and `duplicate_agent`, including blank-name and unknown-id refusals |
| J7 | `cargo test --manifest-path src-tauri/Cargo.toml --lib connector_grants` | 1 test passes: `create_connector` → `grant_connector` → `check_tool_approval` for a write tool, a read tool and an allow override → `revoke_connector` |
| J8 | `cargo test --manifest-path src-tauri/Cargo.toml --lib conversation_history` | 1 test passes: two `save_message` calls → `load_messages` returns them in order with the plan JSON, newest-first `list_conversations`, empty history for an unknown conversation |
| J9 | `cargo test --manifest-path src-tauri/Cargo.toml --lib pinned_data` | 1 test passes: pins for two nodes list back sorted with the JSON value parsed, repinning a node replaces its row, `unpin_agent_data` removes one, another agent's list is empty |
| J10 | `npm run build` | `vue-tsc` clean and Vite build succeeds |
| J11 | `npx vitest run` | 89 tests pass across 12 files (canvas adapter, simulation, layout, stores, App agent actions, model-selector Pull dialog). The `modelSelectorPull` file covers the Pull dialog opening without `window.prompt`, cancel, Escape-to-close and the listener being removed afterwards, blank-name refusal, trimmed submission, Enter, and the dropdown entry opening it. `appAgentActions` mounts `App.vue` with `services/ipc.ts` and the Tauri file dialogs mocked and covers the automated half of D2, D3, D5 (export side), D6 (import side) and F5: rename and duplicate (trim, blank refusal, backend refusal keeps the dialog open), export (writes the returned document to the chosen path, cancel writes nothing, failed export never offers a file, unwritable file reported), import (single path string from the dialog, cancel, unreadable file, refused document) and save version (version saved then the optional file copy, cancel, unwritable copy) |
| J12 | `npm run check:commands` | 63 `#[tauri::command]` functions, each registered exactly once in `generate_handler!`. Exits 1 naming the command and its file:line when one is defined but unregistered (the item-7 shape), when a registered name has no definition, or when one is registered twice |

`J1` runs the whole workspace. `J3`–`J9` are the seven app-crate modules, one row each, so a module
that stops running is visible instead of hidden inside a total; `cargo test --lib` with no filter
still runs all six. Those rows need GTK/WebKit dev packages and RGBA icons. If the test binary fails
to load before printing anything — `STATUS_ENTRYPOINT_NOT_FOUND (0xc0000139)` did on the Windows
development host — treat it as an environment failure and record the gate as unrun, not passed.
`J12` needs only Node: it parses the sources instead of running the app crate, so it still runs on
a host where that test binary will not load.

---

## 4. Example workflows

Each workflow is a scripted session that touches several suites at once. Run them in order on a clean database; WF-7 expects the state WF-1…WF-6 left behind.

### WF-1 — Support triage graph, simulation first

**Goal:** author a graph, see validation block it, then see a clean run — the core loop.
**Suites:** B1–B5, C1–C3, C7, C10, D1.
**Setup:** desktop app, clean database, Canvas workspace.

1. `Ctrl/Cmd+N` → name **QA Triage**, description "Routes a support message and drafts a reply" → **Create Agent**.
2. Confirm the canvas holds one **Entry Point**.
3. Drag **Prompt Weaver**, set Temperature `0.2`.
4. Wire `Entry Point.Message` → `Prompt Weaver.Message`.
5. Drag **Result Terminal**, wire `Prompt Weaver.Completion` → `Result Terminal.Message`.
6. **Run simulation.** Expect: chip Running → **Succeeded**, summary `3 of 3 nodes simulated`, three green cards, wires recoloured, and Prompt Weaver's **Last simulation** showing a JSON output with no error.
7. **Clear.** Painting returns to normal.
8. Drag a **Web Courier** anywhere, leave `URL` unwired. **Run simulation.** Expect: blocked list `UNCONNECTED_INPUT · Web Courier`, Web Courier marked on the canvas, nothing executed, chip *not* Failed.
9. Select Web Courier and press `B`. **Run simulation.** Expect: **Succeeded**, `3 of 3` (the disabled block never reaches the engine), Web Courier painted skipped.
10. Press `B` again and run: blocked once more. Then delete Web Courier.
11. Quit and relaunch.

**Pass criteria:** steps 6, 8, 9, 10 behave exactly as above; after restart the agent is in the library and the canvas is empty (documented limit, not a defect). The run that succeeded leaves no "invalid graph" marking behind.

### WF-2 — Oppy from interview to portable agent file

**Goal:** exercise the chat path, plan editing, version control and import/export round trip.
**Suites:** F1–F5, D2, D5, D6, E6.

1. Switch to **Oppy**, create **Weekly Digest** ("Summarises a week of support tickets").
2. Tell Oppy the goal and the audience. Confirm the subtitle phases and that `Shift+Enter` adds a line.
3. **Build Agent.** Read the plan: goal, three steps, at least one tool, one trigger, one output.
4. Edit step 1's title to `Collect the week's tickets`; set the trigger to *Scheduled* with config `{"cron":"0 9 * * MON"}`. Reopen the agent: both survive.
5. **Save Version** as `v1-baseline`. Edit the plan (add an output), **Save Version** as `v2-output`. **Compare** `v1-baseline`: the diff shows the new output. **Restore** `v1-baseline`.
6. **Export** the agent, edit the JSON's `name` to `Weekly Digest (imported)`, then re-import it via ⋯ → **Import Agent**. The imported copy must carry the same plan and model, with a new id, and the import dialog closes on success.
7. Open the imported agent and compare its plan with the original.

**Pass criteria:** plan edits persist; versions compare and restore correctly; the imported agent's plan matches the exported one field for field; no duplicate-version rows appear for the same name.

### WF-3 — Library lifecycle and a local marketplace

**Goal:** every library action plus template install from a real HTTP source.
**Suites:** D1–D6, H1–H6.
**Setup:** Appendix A catalogue served on `:8099`.

1. Create **Scratch Agent**. Rename it to **Scratch Agent v2**; duplicate it; export it; delete the duplicate.
2. Add the source `QA Catalog` → `http://127.0.0.1:8099/catalog.json`; load it; install **Digest Formatter**.
3. Find the installed agent in the library, open it, and check its plan came from the catalogue's `specJson`.
4. Switch the source URL to `/bad.json`, load: expect a parse error. Switch back.
5. Import the file exported in step 1; delete **Scratch Agent v2**; restart.

**Pass criteria:** the catalogue agent exists once, is marked Installed, and survives restart; the deleted agent does not return; the error path never leaves a half-installed agent.

### WF-4 — Canvas toolkit stress

**Goal:** prove the authoring tools hold up on a graph that needs them.
**Suites:** B2–B14, C4, C5, C6.

1. On a fresh canvas, drop nine blocks: Prompt Weaver ×2, Task Orchestrator, Web Courier, Logic Gate, Stream Merger, Script Vault, Result Terminal ×2.
2. Wire a valid chain from the Entry Point through Orchestrator to one Terminal. Leave the second cluster only loosely connected.
3. Shift-click the second cluster and press `G`; label check: `Group 1 · n`.
4. `Ctrl/Cmd+F` → type `weav` → `Enter` twice → `Escape`. Both Prompt Weavers are visited and selected in turn.
5. ⋯ → **Auto layout**; undo twice: layout reverts, then the last edit before it reverts.
6. Create a deliberate cycle between the two Prompt Weavers (Completion → System both ways) and Run: `CYCLE_DETECTED`, blocked.
7. Break the cycle, add a second Entry Point if the palette allows, and Run: `MULTIPLE_TRIGGERS`.
8. Remove the second Entry Point, wire the second cluster into the second Terminal, and Run.

**Pass criteria:** find visits exactly the matches; layout is one undo step; both validator errors are named and marked; the final run either succeeds with every connected block counted, or blocks on a real error whose message you agree with. Record the exact summary text.

### WF-5 — Failure drills, one per validator code

**Goal:** confirm each refusal is specific, actionable and non-destructive.
**Suites:** C4–C10.

For each row: build the smallest graph that triggers it, run, fix, run again.

| Code | Smallest trigger | Expect after fixing |
| --- | --- | --- |
| `NO_TRIGGER` | Delete the Entry Point | Succeeds |
| `MULTIPLE_TRIGGERS` | Two Entry Points | Succeeds after removing one |
| `CYCLE_DETECTED` | Prompt Weaver A → B → A | Succeeds after breaking the loop |
| `UNCONNECTED_INPUT` | Web Courier with no URL | Succeeds after wiring or deleting it |
| `TYPE_MISMATCH` | Wire whose port types are incompatible | Succeeds after rerouting |
| `DANGLING_EDGE` / `UNKNOWN_PORT` | Not constructible from the UI (covered by J1/J2) | — |

**Pass criteria:** no case executes any block while blocked; each message names the block or port involved; the graph's contents are unchanged by a blocked run; the summary after a fix reflects the new run, with no leftovers.

### WF-6 — Model and chat loop

**Goal:** the live model path end to end.
**Suites:** G1–G5, F2–F3.

1. Pull `llama3.2:1b` (G2), wait for the dropdown to re-enable, select it.
2. In Oppy, ask a question answerable in one sentence; confirm the answer streams and the message list scrolls to the newest message.
3. Rebuild the agent plan with the small model and check the plan renders.
4. Save a dummy provider key (G4), reopen the dialog, confirm masking, then restart and confirm persistence.
5. Stop Ollama and send a message: expect a visible error and no stuck "thinking" state; restart Ollama and send again.

**Pass criteria:** streaming works, failures are visible and recoverable, no key material is ever displayed in full.

### WF-7 — Restart and durability audit

**Goal:** everything the guide claims is saved, is saved; everything it claims is not, is gone.
**Suites:** D7, E6, F7, I5, I6, C11.

1. Note the state after WF-1…WF-6: agents, skills, knowledge, triggers, pins, templates, plan versions, default model, theme.
2. Quit, back up `opifex.db`, relaunch.
3. Check each item in the "What is saved" table from the guide; check that canvas graph, disabled flags, groups and run painting are gone.
4. Run the Appendix B queries and compare counts with the UI.

**Pass criteria:** a one-to-one match with the guide's table. Any surprise in either direction is an S2 (missing data) or a documentation defect.

---

## 5. Coverage map

| Feature | Cases |
| --- | --- |
| Palette / drag-drop / wiring | B2–B4, WF-1 |
| Undo, redo, delete | B6, B7, B13, WF-4 |
| Find, auto layout, groups, disable | B8–B12, WF-4 |
| Run: validation, painting, inspector, clear | C1–C13, WF-1, WF-5 |
| Library CRUD, import/export | D1–D6, WF-2, WF-3 |
| Persistence | D7–D9, E6, F7, WF-7 |
| Tools, connectors, pins, skills, knowledge, triggers | E1–E12, WF-2 |
| Oppy chat, plan, versions | F1–F7, WF-2 |
| Models, Pull, keys | G1–G6, WF-6 |
| Marketplace | H1–H6, WF-3 |
| Failure handling, browser mode, layout | I1–I7 |
| Rust tests and build | J1–J12 |

---

## 6. Documented limits QA must verify, not "fix"

Confirm each behaves exactly as the guide says; a mismatch is a documentation defect.

1. Canvas graph is session-only and not attached to the selected agent.
2. Runs are simulations: placeholder outputs, no model or tool call, nothing written to the database. There is one run path — the canvas graph sent to `simulate_agent_graph`. The stored-spec command (`run_agent_graph`) and its status query (`get_run_status`) were removed, so nothing in the UI or the backend can start a run from an agent's `spec_json`, and no run is ever read back.
3. Validation happens on **Run**, not while editing.
4. Disabled blocks are honoured only by simulation and are lost on close.
5. Groups are visual, non-nesting, unsaved.
6. Subagents, abilities and channels have commands but no screen. Evaluations, reflections, artifacts, instruction changes, setup steps and messaging modes have tables and no commands at all — their unregistered CRUD was deleted, so there is nothing to reach. Connectors do have a screen (the **Connectors** tab), but the grant is only checked on demand: no run consults it yet, so a granted, approved tool is never actually invoked.
7. Provider choice is stored, with no UI control.
8. A marketplace source that serves nothing yields an empty list; errors are only reported for HTTP/parse failures.

---

## 7. Reporting

Defect template:

```text
ID / date / build:
Case or workflow:
Severity (S1–S4):
Environment (OS, desktop/browser, Ollama model, database state):
Steps:
Actual:
Expected (quote the guide or this plan):
Evidence (screenshot, log excerpt, sqlite row):
```

Sign-off:

| Suite | Cases run | Pass | Fail (IDs) | Deferred (IDs + reason) | Tester / date |
| --- | --- | --- | --- | --- | --- |
| A | 7 | | | | |
| B | 14 | | | | |
| C | 14 | | | | |
| D | 9 | | | | |
| E | 12 | | | | |
| F | 7 | | | | |
| G | 6 | | | | |
| H | 6 | | | | |
| I | 7 | | | | |
| J | 5 | | | | |
| Workflows | 7 | | | | |

---

## Appendix A — local catalogue fixture

Save as `/tmp/opifex-catalog/catalog.json`, then serve it:

```bash
mkdir -p /tmp/opifex-catalog && cd /tmp/opifex-catalog
python3 -m http.server 8099
```

```json
[
  {
    "id": "qa-digest-formatter",
    "name": "Digest Formatter",
    "description": "Turns a week of notes into a formatted digest.",
    "version": "1.0.0",
    "author": "QA",
    "model": "ollama",
    "isStarter": false,
    "specJson": {
      "goal": "Format a week of notes into a digest.",
      "steps": [
        {
          "action": "Collect every note from the last seven days",
          "inputs": [],
          "requiresApproval": false
        },
        {
          "action": "Summarise the notes under three headings",
          "inputs": ["Collect every note from the last seven days"],
          "requiresApproval": true,
          "approvalContext": "The digest goes out to the whole team"
        }
      ],
      "tools": ["Search"],
      "knowledgeSources": ["Support handbook"],
      "triggers": ["Scheduled: 0 9 * * MON"],
      "outputs": ["digest.md"]
    }
  },
  {
    "id": "qa-broken",
    "name": "Broken Template",
    "description": "Installs nothing: its goal is empty.",
    "version": "0.0.1",
    "author": "QA",
    "model": "ollama",
    "isStarter": false,
    "specJson": { "goal": "", "steps": [] }
  }
]
```

Also create `bad.json` containing `{"not":"an array"}` for H5.

Notes: the catalogue is parsed as a JSON **array** of camelCase entries; `specJson` must contain a non-empty `goal` and a `steps` field or the install is refused; `isStarter: true` puts the installed agent under *Starters* instead of *Your Agents*. `specJson` follows `AgentPlan` in `src/types/agent.ts`: `steps` are `{action, inputs, requiresApproval, approvalContext?}` and `tools`, `knowledgeSources`, `triggers`, `outputs` are plain string arrays.

### Appendix A-2 — agent import fixture

Save as `/tmp/opifex-catalog/agent.json` and use it for D6 and WF-2. The field names are camelCase because `Agent` is deserialized with `rename_all = "camelCase"`; `id`, `createdAt`, `updatedAt` and `isStarter` are overwritten on import.

```json
{
  "id": "qa-import-1",
  "name": "Imported QA Agent",
  "description": "Fixture for the import path.",
  "model": "ollama",
  "isStarter": false,
  "specJson": {
    "goal": "Answer a support question from the handbook only.",
    "steps": [
      {
        "action": "Look the answer up in the handbook",
        "inputs": ["the question"],
        "requiresApproval": false
      },
      {
        "action": "Draft the reply with citations",
        "inputs": ["the handbook excerpt"],
        "requiresApproval": true
      }
    ],
    "tools": [],
    "knowledgeSources": ["Support handbook"],
    "triggers": ["App Trigger"],
    "outputs": ["reply text"]
  },
  "createdAt": "2026-01-01T00:00:00Z",
  "updatedAt": "2026-01-01T00:00:00Z"
}
```

Broken variants for the same case: truncate the file mid-object; and copy it with `"goal": "   "`.

## Appendix B — database checks

```bash
DB=~/.local/share/Opifex/opifex.db
sqlite3 "$DB" ".tables"
sqlite3 "$DB" "select id, name, model, is_starter from agents order by created_at desc limit 10;"
sqlite3 "$DB" "select count(*) from skills; select count(*) from knowledge_sources; select count(*) from triggers;"
sqlite3 "$DB" "select * from settings;"
```

Compare each count with what the UI shows after WF-1…WF-6. Row counts are the cheapest way to catch a command that "succeeds" in the UI but writes nothing.

## Appendix C — shortcuts and blocks

| Shortcut | Where | Action |
| --- | --- | --- |
| `Ctrl/Cmd+N` | Anywhere | New agent dialog |
| `Ctrl/Cmd+Z` / `Ctrl/Cmd+Shift+Z`, `Ctrl/Cmd+Y` | Canvas | Undo / redo |
| `Ctrl/Cmd+F`, `Enter`, `Escape` | Canvas | Find in graph, next match, close |
| `Shift+click` | Canvas | Extend selection |
| `G` / `Shift+G` | Canvas | Group / ungroup |
| `B` | Canvas | Disable / enable selected block |
| `Enter` / `Shift+Enter` | Oppy box | Send / newline |

Blocks: Entry Point (trigger), Prompt Weaver (llm), Task Orchestrator (agent), Web Courier (tool), Logic Gate and Stream Merger (control), Script Vault (utility), Result Terminal (output). One Entry Point per graph; a tool block's `Tool` output is what the Tools tab attaches.
