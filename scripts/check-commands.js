#!/usr/bin/env node
/**
 * Guards the problem item 7 cleaned up: a `#[tauri::command]` that nothing can call.
 *
 * Tauri only exposes the commands named in `generate_handler!`. A command left out of
 * that list still compiles, and the stub it leaves behind looks like a feature, so the
 * mistake is invisible to `cargo check`, `cargo test` and the frontend tests. This
 * reads the sources and fails when:
 *   - a `#[tauri::command]` is defined but not registered (the item-7 shape);
 *   - a registered name has no definition (a typo, or the definition was deleted);
 *   - a command is registered twice.
 *
 * Usage: `npm run check:commands` — exit 0 when the wiring matches, exit 1 with a list
 * of what does not.
 */
'use strict';

const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const srcDir = path.join(root, 'src-tauri', 'src');
const libPath = path.join(srcDir, 'lib.rs');

const relative = (file) => path.relative(root, file).replace(/\\/g, '/');

function rustFiles(dir) {
  const files = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'target') files.push(...rustFiles(full));
    } else if (entry.name.endsWith('.rs')) {
      files.push(full);
    }
  }
  return files;
}

/** name -> "src-tauri/src/...:line" for every `#[tauri::command]` function. */
function definedCommands() {
  const found = new Map();
  for (const file of rustFiles(srcDir)) {
    const lines = fs.readFileSync(file, 'utf8').split('\n');
    lines.forEach((raw, index) => {
      if (!/^#\[\s*tauri::command\b/.test(raw.trim())) return;
      // The signature follows, possibly after further attributes and comments.
      for (let i = index + 1; i < lines.length && i <= index + 10; i += 1) {
        const line = lines[i].trim();
        if (line === '' || line.startsWith('//') || line.startsWith('#[')) continue;
        const match = line.match(/\bfn\s+([A-Za-z0-9_]+)\s*[<(]/);
        if (match) found.set(match[1], `${relative(file)}:${i + 1}`);
        return;
      }
    });
  }
  return found;
}

/** Names inside `generate_handler![ ... ]` in lib.rs, in order, with duplicates kept. */
function registeredCommands() {
  const text = fs.readFileSync(libPath, 'utf8');
  const macro = text.indexOf('generate_handler!');
  if (macro === -1) throw new Error(`${relative(libPath)} has no generate_handler! macro`);
  const open = text.indexOf('[', macro);
  if (open === -1) throw new Error('generate_handler! is not called with a bracket list');
  let depth = 0;
  let close = -1;
  for (let i = open; i < text.length; i += 1) {
    if (text[i] === '[') depth += 1;
    else if (text[i] === ']') {
      depth -= 1;
      if (depth === 0) {
        close = i;
        break;
      }
    }
  }
  if (close === -1) throw new Error('generate_handler! bracket list is unclosed');

  return text
    .slice(open + 1, close)
    .replace(/\/\/[^\n]*/g, '')
    .split(',')
    .map((entry) => entry.trim())
    .filter(Boolean)
    .map((entry) => entry.split('::').pop());
}

function main() {
  const defined = definedCommands();
  const registered = registeredCommands();
  const registeredSet = new Set(registered);
  const problems = [];

  for (const [name, where] of defined) {
    if (!registeredSet.has(name)) {
      problems.push(`${name} (${where}) is defined but missing from generate_handler!, so no invoke can reach it`);
    }
  }
  for (const name of registeredSet) {
    if (!defined.has(name)) {
      problems.push(`${name} is registered but no #[tauri::command] defines it`);
    }
  }
  const seen = new Set();
  for (const name of registered) {
    if (seen.has(name)) problems.push(`${name} is registered more than once`);
    seen.add(name);
  }

  if (problems.length > 0) {
    console.error('check:commands FAILED');
    for (const problem of problems) console.error(`  - ${problem}`);
    console.error('\nRegister it in the generate_handler! list in src-tauri/src/lib.rs, or delete it.');
    process.exit(1);
  }

  console.log(`check:commands ok - ${defined.size} #[tauri::command] functions, all registered exactly once`);
}

main();
