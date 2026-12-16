# atk-ui

Build UI mockups and navigation flows with an AI agent. Review the saved design on a local browser canvas.

## What you can do

- Author screens with text, images, styles, reusable components, and navigation hotspots.
- Review flows on a zoomable canvas and inspect layouts in color, grayscale, or an authored gaze overlay.
- Export PNG or HTML previews and hand off the design, assets, and reference frames as JSON.

See [instrument replay and physical readability](tools/README.md) for comparing displays against recorded values and reference crops.

## Install

Install a stable Rust toolchain. From the atk-ui source checkout, run:

```sh
cargo install --path . --locked
```

Cargo installs `atk-ui-cli` for your agent and `atk-ui` for the browser viewer. Both go in Cargo's bin directory, usually `~/.cargo/bin`.

## Use with an agent

Add the [`atk-ui` skill](.agents/skills/atk-ui/SKILL.md) using your agent's skill installation instructions. Open the agent in your project directory and give it a task.

> Mock up a settings screen and a confirmation dialog, connect them, and export a PNG preview.

### Reconnect to a long session job

Select the workspace with `--project DIR --session ID`. Send `batch_submit` with a stable `id` and an ordered array of native `commands`. If the client disconnects before receiving an acknowledgement, send the same ID and commands again or query `batch_status` with the ID. Include `reply: 1` to retrieve the first command's saved response after it finishes. Set `path` on individual export commands and resolve relative paths from the project root.

`editor_lease` can report status, renew the idle interval, pin or unpin the host, or close it after the active job finishes. These controls are also available through MCP. Existing synchronous commands and batches keep their reply formats.

## Open the viewer

Run `atk-ui` from your project directory. Open the printed URL to see a workspace picker that updates as workspaces are saved. Choose one to explore its flow, or use the folder button to switch.

The viewer listens on loopback by default. To share the read-only viewer on your local network, run `atk-ui --lan --port 8080` and open `http://<host LAN IP>:8080` from another device, using the host computer's IPv4 address. The viewer prints the selected port if you omit `--port` or pass `--port 0`.

## Learn more

- [Usage and command reference](docs/usage.md) for layouts, components, flows, exports, and debug recordings.

## Related tools

- [atk-mesh](https://github.com/NathanChambers/atk-mesh)
- [atk-audio](https://github.com/NathanChambers/atk-audio)

## License

[MIT](LICENSE)

### Viewer snapshots

Open **Snapshots** in the local viewer. The name is optional. Use **Copy reference** to paste the snapshot name and ID into an agent conversation. Use **Restore** or **Delete** to manage captures. A capture includes the workspace, render mode, selected flow frame and element, and canvas pan and zoom. Stale revisions clear the restored element selection. Saved snapshots are stored under `.ui/viewer-snapshots`.

The CLI and MCP expose `list_viewer_sessions`, `viewer_context`, `list_viewer_snapshots`, and `viewer_snapshot`. Pass the copied ID to `viewer_snapshot`. `viewer_context` can omit the ID when only one viewer tab is active.

## Responsive browser review

For local web projects run `atk ui --responsive responsive.json` from the project root. Use Node with Playwright and Chromium installed, or set ATK_PLAYWRIGHT to the module path and ATK_CHROMIUM to the executable. Standalone usage is `atk-ui-cli --project DIR --responsive responsive.json`.

```json
{"file":"index.html","min":320,"max":1440,"step":1,"height":900,"views":[{"hash":"gallery","ready":".card"}],"overflow":".card,.label","alignment":[{"container":".card","child":"img","top":0,"tolerance":1}]}
```

Choose selectors that express the intended layout. Omit top to compare sibling offsets. Views can override alignment. Inspect the first capture per failing range in the temporary directory. Failure exits nonzero. Use targeted interaction tests for state changes and review representative screenshots for visual quality.
