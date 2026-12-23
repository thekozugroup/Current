//! `current-mcp providers`: how a person adds model endpoints without the app.
//!
//! This is not part of the protocol. An agent that talks MCP cannot reach it.

use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::{IsTerminal, Read, Write},
    path::PathBuf,
    process::ExitCode,
};

use current_core::{
    Core, ErrorReason, Provider, ProviderDraft, ProviderKind, ProviderProbe, ProviderWarning,
    ProviderWarningReason,
};
use serde_json::{Value, json};

use crate::{
    program, render,
    tools::{Miss, pick},
};

pub(crate) const HELP: &str = "\
Set up the model endpoints that simulations run on.

Usage:
  current-mcp providers list
  current-mcp providers add --name <name> --kind <openai|anthropic> --base-url <url>
                            --model <model> [--key-env <variable> | --key-stdin]
                            [--header <name=value>]... [--timeout <seconds>]
  current-mcp providers test <name>
  current-mcp providers remove <name>

Options for add:
  --name <name>        What you call this endpoint
  --kind <kind>        openai for OpenAI-compatible endpoints, anthropic for Anthropic’s
  --base-url <url>     For example https://api.openai.com/v1 or http://localhost:11434/v1
  --model <model>      Model to use when a simulation does not name one
  --key-env <variable> Name of the environment variable that holds the API key. It has to
                       be set for the program that runs the simulation, which is usually
                       your MCP client.
  --key-stdin          Read the API key from standard input and save it. In a terminal you
                       are asked for it and it is not shown. The key goes into
                       secrets.json in the data folder, as when you add it in the app.
  --header <n=v>       Extra header. Can be given more than once. Values are saved with the
                       keys, but while the command runs other programs of this computer can
                       see it, and it may stay in your shell’s history.
  --timeout <seconds>  Longest wait for one reply, 5 to 1800. Defaults to 120.

Options for every command:
  --data-dir <path>    Data folder. CURRENT_DATA_DIR does the same.
  --json               Print JSON
  --help               Print this help

Keys are never printed. The exit code is 0 when the command worked and 1 when not.
";

/// What to do.
#[derive(Debug, PartialEq)]
enum Action {
    Help,
    List,
    Add(Box<New>),
    Remove(String),
    Test(String),
}

/// Where the key of a new endpoint comes from.
#[derive(Debug, PartialEq)]
enum Key {
    None,
    Variable(String),
    Stdin,
}

#[derive(Debug, PartialEq)]
struct New {
    name: String,
    kind: ProviderKind,
    base_url: String,
    model: String,
    key: Key,
    headers: BTreeMap<String, String>,
    timeout: Option<u32>,
}

/// Text for people and the same for scripts.
struct Answer {
    text: String,
    json: Value,
    worked: bool,
}

/// Runs `current-mcp providers ...` with the arguments after `providers`.
pub(crate) fn run(args: Vec<OsString>, data_dir: Option<PathBuf>) -> ExitCode {
    let as_json = args.iter().any(|arg| arg == "--json");
    let answer = parse(args, data_dir).and_then(|(action, data_dir)| perform(action, data_dir));
    let (text, worked) = match answer {
        Ok(answer) if as_json => (format!("{:#}\n", answer.json), answer.worked),
        Ok(answer) => (format!("{}\n", answer.text.trim_end()), answer.worked),
        Err(message) if as_json => (format!("{:#}\n", json!({"error": message})), false),
        Err(message) => {
            // Nothing more can be done when stderr is closed too.
            let _ = writeln!(std::io::stderr(), "Error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let written = std::io::stdout().write_all(text.as_bytes()).is_ok();
    if worked && written {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn parse(
    args: Vec<OsString>,
    mut data_dir: Option<PathBuf>,
) -> Result<(Action, Option<PathBuf>), String> {
    let mut words = Vec::new();
    let mut options: Vec<(String, String)> = Vec::new();
    let mut key_stdin = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let Some(arg) = arg.to_str() else {
            return Err("An argument is not valid Unicode text.".to_owned());
        };
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_owned())),
            _ => (arg, None),
        };
        match flag {
            "--help" | "-h" => return Ok((Action::Help, data_dir)),
            "--json" => {}
            "--key-stdin" => key_stdin = true,
            "--data-dir" => {
                let value = inline.map(OsString::from).or_else(|| args.next());
                let value = value.filter(|value| !value.is_empty());
                data_dir = Some(
                    value
                        .ok_or("--data-dir needs a folder path after it.")?
                        .into(),
                );
            }
            "--name" | "--kind" | "--base-url" | "--model" | "--key-env" | "--header"
            | "--timeout" => {
                let value = inline.or_else(|| args.next()?.into_string().ok());
                let value = value.ok_or_else(|| format!("{flag} needs a value after it."))?;
                if flag != "--header" && options.iter().any(|(name, _)| name == flag) {
                    return Err(format!("{flag} was given twice."));
                }
                options.push((flag.to_owned(), value));
            }
            // The argument could be a key that was pasted in the wrong place.
            _ if flag.starts_with('-') => {
                return Err(format!(
                    "Unknown option{}. See {}.",
                    if looks_like_a_key(flag) {
                        String::new()
                    } else {
                        format!(" {flag}")
                    },
                    program::command("providers --help")
                ));
            }
            _ => words.push(arg.to_owned()),
        }
    }
    let mut words = words.into_iter();
    let command = words.next();
    let named = words.next();
    if words.next().is_some() {
        return Err("There are too many words. Put a name with spaces in quotes.".to_owned());
    }
    let action = match (command.as_deref(), named) {
        (Some("add"), None) => Action::Add(Box::new(new_provider(options, key_stdin)?)),
        (Some("add"), Some(_)) => return Err("Give the name with --name.".to_owned()),
        (None, _) => return Ok((Action::Help, data_dir)),
        (Some(_), _) if key_stdin || !options.is_empty() => {
            return Err("Only providers add takes these options.".to_owned());
        }
        (Some("list"), None) => Action::List,
        (Some("list"), Some(_)) => return Err("providers list takes no name.".to_owned()),
        (Some("remove"), Some(name)) => Action::Remove(name),
        (Some("test"), Some(name)) => Action::Test(name),
        (Some(command @ ("remove" | "test")), None) => {
            return Err(format!("Name the endpoint: providers {command} <name>."));
        }
        (Some(_), _) => {
            return Err("Unknown command. Use providers list, add, test or remove.".to_owned());
        }
    };
    Ok((action, data_dir))
}

fn new_provider(options: Vec<(String, String)>, key_stdin: bool) -> Result<New, String> {
    let mut headers = BTreeMap::new();
    let mut single = BTreeMap::new();
    for (flag, value) in options {
        if flag == "--header" {
            let (name, value) = value
                .split_once('=')
                .filter(|(name, _)| !name.trim().is_empty())
                .ok_or("--header needs a name and a value, as in --header X-Title=Current.")?;
            headers.insert(name.trim().to_owned(), value.to_owned());
        } else {
            single.insert(flag, value.trim().to_owned());
        }
    }
    let missing: Vec<_> = ["--name", "--kind", "--base-url", "--model"]
        .into_iter()
        .filter(|flag| single.get(*flag).is_none_or(String::is_empty))
        .collect();
    if !missing.is_empty() {
        return Err(format!("Missing: {}.", missing.join(", ")));
    }
    let mut take = |flag: &str| single.remove(flag).unwrap_or_default();
    let kind = match take("--kind").as_str() {
        "openai" => ProviderKind::Openai,
        "anthropic" => ProviderKind::Anthropic,
        _ => return Err("--kind is openai or anthropic.".to_owned()),
    };
    let timeout = match take("--timeout").as_str() {
        "" => None,
        text => Some(
            text.parse::<u32>()
                .map_err(|_| "--timeout is a number of seconds.")?,
        ),
    };
    let key = match (take("--key-env"), key_stdin) {
        (variable, true) if !variable.is_empty() => {
            return Err("Use either --key-env or --key-stdin, not both.".to_owned());
        }
        (_, true) => Key::Stdin,
        (variable, false) if variable.is_empty() => Key::None,
        (variable, false) if looks_like_a_key(&variable) => {
            return Err("--key-env takes the name of an environment variable, such as OPENAI_API_KEY. This looks like the key itself, which may now be in your shell’s history: consider revoking it. Use --key-stdin to save a key.".to_owned());
        }
        (variable, false) => Key::Variable(variable),
    };
    Ok(New {
        name: take("--name"),
        kind,
        base_url: take("--base-url"),
        model: take("--model"),
        key,
        headers,
        timeout,
    })
}

/// Starts of keys and of what comes with one that are only a mistake here, on top of those
/// that the engine knows.
const MORE_STARTS: [&str; 3] = ["ghs_", "xox", "Bearer"];

/// Whether a value given as an option or a variable name is neither, most likely a pasted
/// key.
pub(crate) fn looks_like_a_key(value: &str) -> bool {
    let value = value.trim_start_matches('-');
    has_the_shape_of_a_key(value)
        || value.starts_with(|c: char| c.is_ascii_digit())
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Whether any text could be a key.
pub(crate) fn has_the_shape_of_a_key(value: &str) -> bool {
    let value = value.trim();
    (value.len() > 64 && !value.contains(' '))
        || current_core::words::starts_like_a_key(value)
        || MORE_STARTS.iter().any(|start| value.starts_with(start))
        || value.split(['_', '.', ' ']).any(|part| {
            // A long run of letters mixed with digits, as keys have and names do not.
            part.len() >= 20
                && part.chars().any(|c| c.is_ascii_digit())
                && part.chars().any(|c| c.is_ascii_alphabetic())
        })
}

fn read_key() -> Result<String, String> {
    let stdin = std::io::stdin();
    let text = if stdin.is_terminal() {
        rpassword::prompt_password("API key (not shown): ")
            .map_err(|error| format!("The key could not be read: {error}"))?
    } else {
        let mut text = String::new();
        // Far more than any key, so that a wrong pipe cannot fill the memory.
        stdin
            .lock()
            .take(64 * 1024)
            .read_to_string(&mut text)
            .map_err(|_| "The key could not be read from standard input.".to_owned())?;
        text
    };
    let key = text.trim();
    if key.is_empty() {
        return Err("No key was given, so nothing was saved.".to_owned());
    }
    if key.contains(char::is_whitespace) {
        return Err("The key has spaces or line breaks in it, so nothing was saved.".to_owned());
    }
    Ok(key.to_owned())
}

fn words(error: current_core::ApiError) -> String {
    if error.fields.is_empty() {
        return error.message;
    }
    let fields: Vec<_> = error.fields.into_iter().map(|f| f.message).collect();
    fields.join(" ")
}

/// Why the engine refused a new endpoint, in the words of the command line. The engine
/// speaks of the field for the key that the app has. Here a key comes with `--key-stdin`, and
/// one that was typed into the command is in the shell's history.
fn refusal(mut error: current_core::ApiError) -> String {
    for field in &mut error.fields {
        if let Some(ErrorReason::LooksLikeKey | ErrorReason::PartsInUrl) = field.reason {
            let what = match field.field.as_str() {
                "name" => "The value of --name looks like a key, not a name",
                "baseUrl" => "Keys, passwords and parameters do not belong in --base-url",
                "defaultModel" => "The value of --model looks like a key, not a model name",
                "apiKeyEnv" => "The value of --key-env looks like a key, not a variable’s name",
                _ => "What --header was given looks like a key in a place that is not kept secret",
            };
            field.message = format!(
                "{what}, so nothing was saved. If it holds a key, that may now be in your shell’s history: consider revoking it. Use --key-stdin to save a key."
            );
        }
    }
    words(error)
}

/// The warnings of the engine, in the words of the command line.
fn warnings(warnings: &[ProviderWarning]) -> Vec<String> {
    warnings
        .iter()
        .map(|warning| match warning.reason {
            ProviderWarningReason::LooksLikeKey => "Something in this endpoint looks like a key, and it is stored and shown as it is. If it is a key, revoke it, remove the endpoint and add it again with --key-stdin.".to_owned(),
            ProviderWarningReason::Unencrypted => warning.message.clone(),
        })
        .collect()
}

fn perform(action: Action, data_dir: Option<PathBuf>) -> Result<Answer, String> {
    if action == Action::Help {
        return Ok(Answer {
            text: HELP.to_owned(),
            json: json!({"help": HELP}),
            worked: true,
        });
    }
    if let Some(dir) = &data_dir {
        program::use_data_dir(dir);
    }
    let core = crate::open(data_dir).map_err(words)?;
    match action {
        Action::Help | Action::List => list(&core),
        Action::Add(new) => add(&core, *new),
        Action::Remove(name) => {
            let provider = find(&core, &name)?;
            core.delete_provider(&provider.id).map_err(words)?;
            Ok(Answer {
                text: format!("Removed “{}” and its saved key.", provider.name),
                json: json!({"removed": true, "id": provider.id, "name": provider.name}),
                worked: true,
            })
        }
        Action::Test(name) => test(&core, &find(&core, &name)?),
    }
}

fn find(core: &Core, wanted: &str) -> Result<Provider, String> {
    pick(core.providers().map_err(words)?, wanted).map_err(|miss| match miss {
        Miss::Several => format!(
            "Several endpoints have this name. Use the id from {}.",
            program::command("providers list --json")
        ),
        Miss::None => format!(
            "There is no endpoint with this name. See {}.",
            program::command("providers list")
        ),
    })
}

/// An endpoint for scripts. Holds no key and no header value.
fn shown(provider: Provider) -> Result<Value, String> {
    serde_json::to_value(crate::tools::provider_out(provider))
        .map_err(|error| format!("The result could not be written: {error}."))
}

fn key_text(provider: &Provider) -> String {
    let variable = provider.api_key_env.as_deref().unwrap_or_default();
    match (provider.key_source, variable) {
        (current_core::KeySource::Stored, _) => "saved".to_owned(),
        (current_core::KeySource::Env, name) => format!("from {name}"),
        (current_core::KeySource::None, "") => "none".to_owned(),
        (current_core::KeySource::None, name) => format!("from {name}, not set here"),
    }
}

/// The names of the headers whose values are kept secret, to go behind the key.
fn headers_text(gap: &str, provider: &Provider) -> String {
    let names: Vec<_> = provider
        .headers
        .keys()
        .filter(|name| current_core::providers::is_secret_header(name))
        .map(String::as_str)
        .collect();
    if names.is_empty() {
        String::new()
    } else {
        format!("{gap}secret headers {}", names.join(", "))
    }
}

fn list(core: &Core) -> Result<Answer, String> {
    let providers = core.providers().map_err(words)?;
    let mut text = String::new();
    if providers.is_empty() {
        text.push_str(&format!(
            "No endpoints yet. To add one, see {}.",
            program::command("providers add --help")
        ));
    }
    for p in &providers {
        text.push_str(&format!(
            "{}\n  {}  model {}  key {}{}\n",
            p.name,
            p.base_url,
            p.default_model,
            key_text(p),
            headers_text("  ", p)
        ));
    }
    let list = providers
        .into_iter()
        .map(shown)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Answer {
        text,
        json: json!({"providers": list}),
        worked: true,
    })
}

fn add(core: &Core, new: New) -> Result<Answer, String> {
    if core
        .providers()
        .map_err(words)?
        .iter()
        .any(|p| p.name == new.name)
    {
        return Err(
            "An endpoint with this name exists. Remove it first, or choose another name."
                .to_owned(),
        );
    }
    let (api_key, api_key_env) = match new.key {
        Key::None => (None, None),
        Key::Variable(name) => (None, Some(name)),
        Key::Stdin => (Some(read_key()?), None),
    };
    let provider = core
        .create_provider(ProviderDraft {
            name: Some(new.name),
            kind: Some(new.kind),
            base_url: Some(new.base_url),
            default_model: Some(new.model),
            models: None,
            headers: Some(new.headers),
            api_key,
            api_key_env,
            timeout_secs: new.timeout,
        })
        .map_err(refusal)?;
    let mut warnings = warnings(&provider.warnings);
    if let (current_core::KeySource::None, Some(name)) =
        (provider.key_source, &provider.api_key_env)
    {
        warnings.push(format!(
            "The variable {name} is not set here. Set it for the program that runs simulations, for example in your MCP client’s configuration."
        ));
    }
    let mut text = format!(
        "Added “{}” ({}, model {}, key {}{}).",
        provider.name,
        provider.base_url,
        provider.default_model,
        key_text(&provider),
        headers_text(", ", &provider)
    );
    for warning in &warnings {
        text.push_str(&format!("\nWarning: {warning}"));
    }
    text.push_str(&format!(
        "\nCheck it with {}, followed by the name.",
        program::command("providers test")
    ));
    Ok(Answer {
        text,
        json: json!({"provider": shown(provider)?, "warnings": warnings}),
        worked: true,
    })
}

fn test(core: &Core, provider: &Provider) -> Result<Answer, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("The test could not start: {error}"))?;
    let tested = runtime
        .block_on(core.test_provider(ProviderProbe {
            id: Some(provider.id.clone()),
            ..ProviderProbe::default()
        }))
        .map_err(words)?;
    // The endpoint's own words can hold control codes that a terminal would obey.
    let said = tested.remote_text.as_deref().map(render::line);
    let model = render::line(&tested.model);
    let (model, untrusted_model) = if crate::tools::named(None, provider) {
        (Some(model), None)
    } else {
        (None, Some(model).filter(|model| !model.is_empty()))
    };
    let asked = match (&model, &untrusted_model) {
        (Some(model), _) => format!("model {model}"),
        (None, Some(listed)) => format!("the first model of its own list, “{listed}”"),
        (None, None) => "no model".to_owned(),
    };
    let quote = said
        .as_ref()
        .map(|said| format!(" It said: “{said}”"))
        .unwrap_or_default();
    let mut text = match &tested.error {
        None => format!(
            "“{}” replied in {} ms with {asked}.",
            provider.name, tested.latency_ms
        ),
        Some(error) => format!("“{}” did not work: {error}{quote}", provider.name),
    };
    let warnings = warnings(&tested.warnings);
    let warning = (!warnings.is_empty()).then(|| warnings.join(" "));
    if let Some(warning) = &warning {
        text.push_str(&format!("\nWarning: {warning}"));
    }
    Ok(Answer {
        text,
        json: json!({
            "name": provider.name, "ok": tested.ok, "model": model,
            "untrusted_model": untrusted_model,
            "latency_ms": tested.latency_ms, "error": tested.error,
            "untrusted_endpoint_text": said, "warning": warning
        }),
        worked: tested.ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(args: &[&str]) -> Result<Action, String> {
        parse(args.iter().map(OsString::from).collect(), None).map(|(action, _)| action)
    }

    const ADD: [&str; 9] = [
        "add",
        "--name",
        "A",
        "--kind",
        "openai",
        "--base-url",
        "http://localhost:1/v1",
        "--model",
        "m",
    ];

    fn add_with(more: &[&str]) -> Result<Action, String> {
        action(&[&ADD[..], more].concat())
    }

    #[test]
    fn commands_are_read() {
        assert_eq!(action(&[]), Ok(Action::Help));
        assert_eq!(action(&["add", "--help"]), Ok(Action::Help));
        assert_eq!(action(&["list", "--json"]), Ok(Action::List));
        assert_eq!(
            action(&["test", "My box"]),
            Ok(Action::Test("My box".into()))
        );
        let Ok(Action::Add(new)) = add_with(&["--header=X-Title=a=b", "--timeout", "30"]) else {
            panic!("not read");
        };
        assert_eq!(new.headers["X-Title"], "a=b");
        assert_eq!(new.timeout, Some(30));
        assert_eq!(new.key, Key::None);
        for bad in [
            &["remove"][..],
            &["list", "x"],
            &["list", "--name", "x"],
            &["nope"],
            &["add", "--name", "x"],
            &["test", "a", "b"],
            &["list", "--what"],
        ] {
            assert!(action(bad).is_err(), "{bad:?}");
        }
        assert!(add_with(&["--key-env", "A_KEY", "--key-stdin"]).is_err());
        assert!(add_with(&["--name", "twice"]).is_err());
    }

    #[test]
    fn a_pasted_key_is_refused_and_not_repeated() {
        for name in [
            "OPENAI_API_KEY",
            "openrouter_api_key",
            "AZURE_OPENAI_GPT4_API_KEY_EASTUS2",
            "TOKEN",
        ] {
            assert!(add_with(&["--key-env", name]).is_ok(), "{name}");
        }
        for key in [
            "sk-abc",
            "gsk_Zr8yQ1",
            "ghs_16C7e42F292c6912E7",
            "AIzaSyA1234567890abcdefg",
            "AKfjq3Lm9Zt2Qv8Xc4Bn7Ds1",
            "0123456789abcdef0123456789abcdef",
            "org_a81jf0qk2mzp4nd7sxe9rtb",
            "has space",
        ] {
            let message = add_with(&["--key-env", key]).unwrap_err();
            assert!(!message.contains(key), "{message}");
        }
    }
}
