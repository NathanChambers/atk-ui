---
name: atk-ui
description: Use atk-ui to author, inspect, render, or export UI mockups and navigation flows. Apply when the user invokes $atk-ui, requests work on an atk-ui workspace, or asks to use atk-ui-cli or atk-ui.
---

# atk-ui

When project intent or source paths are missing and Workspace is available, run `atk workspace brief <task-id-or-asset-uri>`. Follow the relevant decision and reference links. Skip this step for standalone work or a current brief.

Use `session_manifest` to find the affected screen and its assets. Use `session_inspect` for the design and revision needed to edit it. Preview at the destination size with realistic content.

With dynamic MCP, call `select_workspace` with the absolute project root and session. For a new session set `create:true` and follow with the native creation command. Use `schema` for discovery, `execute` with a native JSON command in `request`, and `preview` for inline images. To switch projects call `select_workspace` again. Follow an explicit user preference for either transport. If atk-ui cannot perform a required operation, explain the limitation and ask before switching to external authoring.

## Physical displays

For a stateful instrument in the source checkout, use `tools/instrument.py` and `tools/README.md` to replay telemetry, measure text in physical units and compare with an aligned reference crop. Check the actual seated projection separately. Refer to `tools/creative-bench/WORKFLOW.md` at the toolkit root for recorded viewpoints.

## Select the project and session

- Check `atk-ui-cli --help` and `atk-ui --help`. If the tools are unavailable on PATH, run `cargo build --locked` in the atk-ui source checkout and use its `target/debug` binaries (`.exe` on Windows).
- Run the tools from the intended project directory or pass `--project DIR`. Use `project_list` to find saved sessions under `.ui/sessions/`.
- Pass `--session ID` for session commands. Use `session_start` with a fresh ID for a new mockup or `session_duplicate` to branch an existing design.
- For a fixed stdio MCP target, launch `atk-ui-cli --mcp --project DIR --session ID`. Use a separate process for each MCP target.

## Inspect and edit

- If the command contract is uncertain, send `{"command":"help"}`. Pass JSON via stdin or `--file FILE`. In PowerShell, use `'{"command":"project_list"}' | atk-ui-cli --project .`.
- Use `element_patch` for targeted edits and `component_element_patch` for changes shared by component instances. Geometry uses design pixels. Later elements paint above earlier ones.
- Put `expectedRevision` on writes that depend on inspected state. Use a `batch` command for related edits that must commit together and put the revision guard on the batch itself. Use MCP `run_batch` or a CLI JSON array for ordered commands with known inputs. Earlier successful steps remain applied if a later step fails. Check the replies before retrying.
- Use `batch_submit` with a stable `id` and native `commands` for long edits, renders, or exports. Keep `--project` and `--session` the same when polling `batch_status`. If acknowledgement is lost, check status or repeat the same ID and commands. Fetch individual replies by their one-based `reply` index. If a job is interrupted, inspect the saved design and receipts before resubmitting any work.
- Use `session_validate` after authoring changes. Flow edges must match actions that reach their destination frames.

## Preview and deliver

- Use `session_render` with `format: "png"` and a fresh `path` for visual review. Select `screen` for an authored screen or `frame` to replay a saved flow path. Open the PNG when visual evidence matters.
- Use `preview_action` with a target from the default JSON render to exercise a transition or control. Use `preview_reset` to return the CLI preview to the entry state. Design edits invalidate the CLI preview.
- Use `session_export` with a fresh `.html` path when an offline preview is requested.
- Set `path` on each background export and resolve relative paths from the project root. Use `editor_lease` to renew or pin a job host during a long editing session or close it after the active job drains.
- For a browser preview, run `atk-ui --project DIR` and share the URL it prints. Use `--port PORT` if the default port `7881` is occupied. The read-only viewer reads saved sessions independently of the CLI preview cursor.
- Report the session ID and requested artifact paths.

## Responsive browser review

For local web projects run `atk ui --responsive responsive.json` from the project root. Use Node with Playwright and Chromium installed, or set ATK_PLAYWRIGHT to the module path and ATK_CHROMIUM to the executable. Standalone usage is `atk-ui-cli --project DIR --responsive responsive.json`.

```json
{"file":"index.html","min":320,"max":1440,"step":1,"height":900,"views":[{"hash":"gallery","ready":".card"}],"overflow":".card,.label","alignment":[{"container":".card","child":"img","top":0,"tolerance":1}]}
```

Choose selectors that express the intended layout. Omit top to compare sibling offsets. Views can override alignment. Inspect the first capture per failing range in the temporary directory. Failure exits nonzero. Use targeted interaction tests for state changes and review representative screenshots for visual quality.
