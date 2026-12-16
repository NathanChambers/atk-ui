mod build_identity;
mod editor_jobs;
#[allow(dead_code)]
mod mcp;

mod recording;

use serde_json::{Value, json};
use std::{
    env, fs,
    ffi::OsString,
    io::{self, IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use atk_ui::{Result, project::{Project, identifier}};

mod discovery;
fn main() -> ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--interfaces")) {
        if let Err(error) = discovery::interfaces() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return std::process::ExitCode::SUCCESS;
    }
    if std::env::args_os().skip(1).eq([std::ffi::OsStr::new("--discover")]) {
        if let Err(error) = discovery::discover() {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return std::process::ExitCode::SUCCESS;
    }
    if std::env::args_os().skip(1).eq([std::ffi::OsStr::new("--manifest")]) {
        let manifest = serde_json::json!({
            "editor": {"schema":1,"scope":"session","actions":["status","renew","pin","unpin","close_when_idle"],"transport":"editor_lease"},
            "interfaces": {"schema":1,"args":["--interfaces","SESSION"],"root":"cwd"},
            "exchange": {
                "schema": 1,
                "inputs": [{"format":"image/png","command":"sprite_import","mode":"file","usage":"Pass id and project-relative PNG path. Copies image data into the session."}],
                "outputs": [{"format":"image/png","command":"session_render","usage":"Set format to png and path to a project-relative output file."}]
            },
            "discovery": {"schema":1,"args":["--discover"],"root":"cwd"},
            "schema": 1,
            "id": "ui",
            "version": env!("CARGO_PKG_VERSION"),
            "capabilities": ["screen.design", "screen.render", "flow.preview"],
            "produces": ["image/png", "text/html"],
            "consumes": ["application/json", "image/png"],
            "usage": "atk-ui-cli --session forecast --file recipes/display.json. Include session_render with format png and a project-relative path."
        });
        println!("{manifest}");
        return ExitCode::SUCCESS;
    }

    if let Err(error) = run() {
        let reply = json!({"ok":false,"error":error.to_string()});
        if env::args().any(|argument| argument == "--mcp") {
            eprintln!("{reply}");
        } else {
            println!("{reply}");
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<()> {
    let mut project = PathBuf::from(".");
    let mut session = String::from("default");
    let mut source = None;
    let mut output = None;
    let mut batch = false;
    let mut debug = false;
    let mut mcp_mode = false;
    let mut commands = false;
    let mut editor_job_host = false;
    let mut args = env::args().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--replay") {
        args.next();
        let path = args.next().ok_or("--replay requires a recording file")?;
        let frame = match args.next() {
            None => None,
            Some(option) if option == "--frame" => {
                let value = args.next().ok_or("--frame requires a nonnegative number")?;
                Some(value.parse().ok().ok_or("--frame requires a nonnegative number")?)
            }
            _ => return Err("Use --replay FILE [--frame NUMBER]".into()),
        };
        if args.next().is_some() {
            return Err("Use --replay FILE [--frame NUMBER]".into());
        }
        return recording::replay(Path::new(&path), frame);
    }
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "atk-ui-cli [--project DIR] [--session ID] [--batch] [--file FILE | --input FILE | --command JSON] [--output FILE]\nSend one JSON command or an array via stdin. Use --batch to require an array. Use --output for a single export command. Send {{\"command\":\"help\"}} for command discovery."
                );
                println!("Use --project DIR --responsive CONFIG.json for offline browser checks.\nUse --mcp to serve MCP over stdio or --commands for machine-readable help.");
                println!("Use batch_submit, batch_status, and editor_lease for reconnectable session jobs.");
                println!("Use --debug to record requests, replies, and saved session state. Use --replay FILE to read a recording.");
                return Ok(());
            }
            "--version" | "-V" => {
                build_identity::print_version()?;
                return Ok(());
            }
            "--responsive" => {
                let config=args.next().ok_or("expected project-relative JSON config")?;
                if args.next().is_some(){return Err("--responsive CONFIG must be last".into());}
                let status=std::process::Command::new("node").current_dir(&project)
                    .args(["-e",include_str!("../tools/responsive.cjs"),"--",&config]).status()?;
                if !status.success(){return Err("responsive inspection failed".into());}
                return Ok(());
            }
            "--project" => {
                project = PathBuf::from(args.next().ok_or("--project requires a directory")?)
            }
            "--session" => session = args.next().ok_or("--session requires an ID")?,
            "--batch" if !batch => batch = true,
            "--debug" if !debug => debug = true,
            "--mcp" => mcp_mode = true,
            "--commands" => commands = true,
            "--editor-job-host" => editor_job_host = true,
            "--output" | "-o" if output.is_none() => {
                output = Some(args.next().ok_or("--output requires a path")?);
            }
            "--file" | "--input" | "-i" | "--command" if source.is_none() => {
                let input = args
                    .next()
                    .ok_or_else(|| format!("{arg} requires a value"))?;
                source = Some(if arg == "--command" {
                    input
                } else {
                    fs::read_to_string(input)?
                });
            }
            _ => return Err(format!("Unexpected or repeated argument {arg}").into()),
        }
    }
    if editor_job_host {
        let root = fs::canonicalize(&project)?;
        env::set_current_dir(&root)?;
        let project = Project::new(root);
        let directory = editor_session_directory(&project, &session)?;
        editor_jobs::serve(&directory, move |request| {
            let mut reply = match execute_with_receipt(&project, &session, &request) {
                Ok(reply) => reply,
                Err(error) => return json!({"ok":false,"error":error.to_string()}),
            };
            let same_session = reply["result"]["session"].as_str() == Some(session.as_str());
            let reads_session = request["command"] == "session_inspect";
            if (same_session || reads_session) && let Some(revision) = reply["result"]["revision"].as_u64() {
                reply["saved_revision"] = json!(revision);
            }
            reply
        })?;
        return Ok(());
    }

    if mcp_mode || commands {
        let project = Project::new(project);
        let help = project.execute(&session, &json!({"command":"help"}))?;
        let mut catalog: Vec<_> = help.as_object().unwrap().iter()
            .filter(|(name, value)| value.is_object() && !matches!(name.as_str(), "appearance" | "component_instance" | "tasks" | "read_topic" | "all_topics"))
            .map(|(name, example)| {
                if name == "session_check" {
                    mcp::session_check_tool()
                } else {
                    mcp::example_tool(name, example)
                }
            })
            .collect();
        catalog.push(mcp::batch_tool("run_batch"));
        catalog.extend(editor_jobs::tools());
        if commands {
            println!("{}", json!({"tools":catalog}));
            return Ok(());
        }
        return Ok(mcp::serve("atk-ui", &catalog, true, |name, arguments| {
            mcp_execute(&project, &session, name, arguments)
        })?);
    }

    let source = match source {
        Some(source) => source,
        None => {
            if io::stdin().is_terminal() {
                return Err("Provide JSON commands, use --help, or run atk-ui for the viewer".into());
            }
            let mut source = String::new();
            io::stdin().read_to_string(&mut source)?;
            source
        }
    };
    let mut value: Value = serde_json::from_str(source.trim_start_matches('\u{feff}'))?;
    if let Some(output) = output {
        if batch || value.is_array() {
            return Err("--output requires a single export command. Set path on individual batch commands.".into());
        }
        if !writes_artifact(&value) {
            return Err("--output requires an export command".into());
        }
        if value.get("path").is_some() {
            return Err("Specify either --output or the JSON path field".into());
        }
        let path = env::current_dir()?.join(output);
        if value["command"] == "session_render" && value.get("format").is_none() {
            let extension = path.extension().and_then(|extension| extension.to_str());
            if let Some(format @ ("png" | "html" | "json")) = extension {
                value["format"] = json!(format);
            }
        }
        value["path"] = json!(path);
    }
    let requests = match value {
        Value::Array(requests) => {
            if !(1..=1024).contains(&requests.len()) {
                return Err("Batch input must be a JSON array of 1..1024 commands".into());
            }
            for (index, request) in requests.iter().enumerate() {
                if !request["command"].as_str().is_some_and(|name| !name.is_empty()) {
                    return Err(format!("Command {}: expected a JSON object with a nonempty command string", index + 1).into());
                }
            }
            requests
        }
        _ if batch => return Err("Batch input must be a JSON array of 1..1024 commands".into()),
        request => vec![request],
    };
    let directory = project.join(".ui").join("recordings");
    let project = Project::new(project);
    let mut recording = if debug {
        let state = recorded_state(&project, &session, &Value::Null);
        Some(recording::Recording::create(&directory, &session, state)?)
    } else {
        None
    };
    let mut stdout = io::stdout().lock();
    for request in requests {
        if let Some(recording) = &mut recording {
            recording.begin(&request)?;
        }
        let result = mcp::call_local(request.clone(), "run_batch", |name, arguments| {
            mcp_execute(&project, &session, name, arguments)
        });
        if let Some(recording) = &mut recording {
            let state = recorded_state(&project, &session, &request);
            let reply = match &result {
                Ok(reply) => reply.clone(),
                Err(error) => json!({"ok": false, "error": error.to_string()}),
            };
            recording.finish(&reply, state)?;
        }
        let reply = result?;
        writeln!(stdout, "{reply}")?;
    }
    Ok(())
}


fn mcp_execute(project: &Project, session: &str, name: &str, arguments: &Value) -> std::result::Result<Value, String> {
    let execute = |request: &Value| execute_with_receipt(project, session, request).map_err(|error| error.to_string());
    if name == "run_batch" {
        return Ok(mcp::run_batch(mcp::batch_commands(arguments)?, execute));
    }
    let request = mcp::native_command(name, arguments)?;
    if editor_jobs::is_control(name) {
        let directory = editor_session_directory(project, session).map_err(|error| error.to_string())?;
        let project_root = fs::canonicalize(project.root()).map_err(|error| error.to_string())?;
        let launch_args = [OsString::from("--project"), project_root.into_os_string(), "--session".into(), session.into()];
        return editor_jobs::route(&directory, &launch_args, &request);
    }

    execute(&request)
}

fn editor_session_directory(project: &Project, session: &str) -> Result<PathBuf> {
    let session = identifier(session, "Session ID")?;
    Ok(project.root().join(".ui").join("editor-sessions").join(session))
}

fn recorded_state(project: &Project, session: &str, request: &Value) -> Value {
    let document = project.read(session).ok();
    let preview = project.execute(session, &json!({"command": "preview_inspect"})).ok();
    let duplicate = if request["command"] == "session_duplicate" {
        request["to"].as_str().and_then(|id| project.read(id).ok())
    } else {
        None
    };
    json!({"document": document, "preview": preview, "duplicate": duplicate})
}

fn execute_with_receipt(project: &Project, session: &str, request: &Value) -> Result<Value> {
    let result = project.execute(session, request)?;
    let mut reply = json!({"ok":true,"command":request["command"],"result":result});
    if writes_artifact(request) && let Some(path) = result["path"].as_str() {
        reply["written"] = json!({"path": fs::canonicalize(path)?, "bytes": fs::metadata(path)?.len()});
    }
    Ok(reply)
}

fn writes_artifact(request: &Value) -> bool {
    matches!(
        request["command"].as_str(),
        Some("image_compare" | "session_handoff" | "asset_read" | "session_render" | "session_export")
    )
}
