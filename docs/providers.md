# Endpoints

Each model endpoint has a type, a base URL, a key if it needs one and the models you use. Add endpoints in **Settings**. A simulation can only use an endpoint you have added.

## Add an endpoint

1. Open **Settings** and add an endpoint.
2. Pick a preset, or pick **Custom endpoint** and choose the type.
3. Check the base URL.
4. Enter an API key, or the name of an environment variable that holds it.
5. Choose a model. Current can ask the endpoint for its list, or you can type the model name. The list has the newest models first if the endpoint gives dates, and by name if not. It leaves out models that are clearly not for conversation, such as those for embeddings, speech, images and moderation. You can still type the name of one.
6. Test the connection. Current asks the model for one word and shows how long it took or what the endpoint said. Without a model it checks only the address and the key. Some endpoints list their models to anyone; Current then says that the key was not checked.

You can save an endpoint without a test or a model. Current shows what is missing until you add it.

Presets contain no model names, because those change often.

## Endpoint types

| Type | Requests Current sends | How the key is sent |
| --- | --- | --- |
| OpenAI-compatible | `POST {base URL}/chat/completions` and `GET {base URL}/models` | `Authorization: Bearer <key>` |
| Anthropic | `POST {base URL}/v1/messages` and `GET {base URL}/v1/models` | `x-api-key: <key>` |

Without a key, Current sends no key header. If you paste a full route such as `.../chat/completions` or `.../v1/messages` as the base URL, Current removes the route. Keys and query parameters are not accepted inside the URL.

## Presets

| Preset | Type | Base URL | Environment variable often used | Keys or download |
| --- | --- | --- | --- | --- |
| OpenAI | OpenAI-compatible | `https://api.openai.com/v1` | `OPENAI_API_KEY` | [API keys](https://platform.openai.com/api-keys) |
| Anthropic | Anthropic | `https://api.anthropic.com` | `ANTHROPIC_API_KEY` | [API keys](https://platform.claude.com/settings/keys) |
| OpenRouter | OpenAI-compatible | `https://openrouter.ai/api/v1` | `OPENROUTER_API_KEY` | [API keys](https://openrouter.ai/keys) |
| Ollama | OpenAI-compatible | `http://localhost:11434/v1` | none | [Download](https://ollama.com/download) |
| LM Studio | OpenAI-compatible | `http://localhost:1234/v1` | none | [Download](https://lmstudio.ai) |
| Groq | OpenAI-compatible | `https://api.groq.com/openai/v1` | `GROQ_API_KEY` | [API keys](https://console.groq.com/keys) |
| Together AI | OpenAI-compatible | `https://api.together.ai/v1` | `TOGETHER_API_KEY` | [API keys](https://api.together.ai/settings/api-keys) |
| Mistral | OpenAI-compatible | `https://api.mistral.ai/v1` | `MISTRAL_API_KEY` | [API keys](https://console.mistral.ai/api-keys) |
| DeepSeek | OpenAI-compatible | `https://api.deepseek.com` | `DEEPSEEK_API_KEY` | [API keys](https://platform.deepseek.com/api_keys) |
| Google Gemini | OpenAI-compatible | `https://generativelanguage.googleapis.com/v1beta/openai` | `GEMINI_API_KEY` | [API keys](https://aistudio.google.com/apikey) |
| Custom endpoint | OpenAI-compatible (change if needed) | you enter it | you choose | |

## Examples

### OpenAI

Pick the **OpenAI** preset, paste a key and choose a model from the list. If a model wants `max_completion_tokens` in place of `max_tokens`, or does not accept a temperature, Current notices from the error and sends the request again without the problem.

### Anthropic

Pick the **Anthropic** preset. The base URL has no `/v1` at the end. Current sends the header `anthropic-version: 2023-06-01`, asks for low effort and limits temperature to 1, and drops either setting if the model rejects it.

### OpenRouter and Groq

Pick the preset, paste the key and choose a model. Use the model names exactly as the service lists them.

### Ollama

1. Install Ollama and download a model with `ollama pull <model>`.
2. Pick the **Ollama** preset. No key is needed.
3. Choose the model from the list.

### LM Studio

1. In LM Studio, download and load a model, then start its local server.
2. Pick the **LM Studio** preset. No key is needed.
3. Choose the model from the list.

### vLLM

vLLM has no preset. Pick **Custom endpoint**, type OpenAI-compatible, and enter `http://localhost:8000/v1`, which uses vLLM's default port. Change the host and port to match your server. If you started it with `--api-key`, enter that key. See the [vLLM quickstart](https://docs.vllm.ai/en/latest/getting_started/quickstart/).

### Any other OpenAI-compatible server

Pick **Custom endpoint** and enter the URL that comes before `/chat/completions`. The endpoint does not need to support `response_format` or `/models`. If it has no model list, type the model name.

## Keys from environment variables

Instead of saving a key, you can give the name of an environment variable, such as `OPENAI_API_KEY`. Current reads it when it makes a request. A saved key takes priority over the variable.

The field takes a name, not the key: letters, digits and underscores, not starting with a digit, up to 64 characters. If the text looks like a key, Current refuses it, see [Where keys are stored](#where-keys-are-stored).

The variable must be set for the process that runs the simulation. Apps started from a desktop launcher often do not see variables set in your shell profile. For the MCP server, set the variable in your MCP client's configuration.

## Where keys are stored

API keys are saved in `secrets.json` in the data folder. On macOS and Linux only your user account can read the file (mode 0600). The file is not encrypted, so anything that can read your files can read the keys.

Custom header values are treated the same way: they are saved in `secrets.json` and shown as `[hidden]`. The exceptions are a few headers that carry no credential and are useful to see, such as `anthropic-version`, `HTTP-Referer` and `X-Title`; their values are stored in the database and shown as written.

For a key in the API key field, and for the value of any other header, Current guarantees:

- it is saved in `secrets.json` and nowhere else;
- no API response and no message in Current's own words contains it;
- where an endpoint quotes it back, `[hidden]` stands in its place, also when it is written the way JSON or a URL writes it. A secret of fewer than four characters, or one the endpoint has encoded in another way, such as Base64, is not recognised there;
- where a model's answer or a list of models repeats it, `[hidden]` stands in its place too, so it does not reach the database, a report or an export. Here a secret needs at least 12 characters: servers without real keys are given words such as `ollama`, which an answer may use.

The other fields of an endpoint are stored in the database and shown as they are, so Current checks them for a key that went into the wrong place. It checks the model in a simulation's setup too. It knows how the keys of common services are built: how they start, which characters follow and how many, for example `hf_` and 34 letters. It also looks for other long mixes of letters and digits after such a start, and for long mixes without one, which can be a key or an id. A refused text is not saved and not repeated in the message.

| Field | Known kind of key | Other long mix |
| --- | --- | --- |
| Name of the endpoint | Refused | Refused |
| Name of an environment variable | Refused | Refused |
| Name of a header | Refused | Refused |
| Base URL | Refused, and so is anything before an `@`, after a `?` or after a `#` | Warning, except in the host name and for the ids below |
| Model names | Refused | Warning |
| Model in a simulation's setup | Refused | Allowed |
| Value of a header that is shown | Refused | Warning, except for the ids of organizations and projects |

Nothing else is checked. Questions, background, factors, events, names of simulations and all other texts you write are stored as they are and sent to the endpoint, so keep keys out of them.

An id in an address is no key. The account id in the addresses of Cloudflare's AI Gateway and Workers AI, the name of an Azure resource and a UUID between two slashes bring no warning. For 32 hexadecimal digits or a UUID anywhere else, the warning adds that it may be an account id, which is fine.

Names made of words stay allowed, such as `HF_TOKEN` or `hf_token_for_production2024`, and so does the commit of a model after an `@`. A key that is short or built in an unusual way is not recognised in these fields. Enter keys only in the API key field or as the value of a header.

Current does not follow redirects, so a key is only ever sent to the host in the base URL. If an endpoint answers with a redirect, the test shows the address it pointed to beside the error, as words of the endpoint, so you can correct the base URL. When the base URL is plain `http://` to a host other than your own computer, Current warns and names what is sent unencrypted: the key, secret headers or only the prompts. `localhost`, addresses such as `127.0.0.1`, `[::1]` and `0.0.0.0` count as your own computer.

A saved key and saved header values stay with the host they were saved for. When you change the base URL to another host or port, Current saves nothing and sends nothing, neither for a test nor to fetch models, and names the new host. Enter the key for that host, or confirm that the saved one may go there. A program that uses the API confirms by sending the host as `sendKeyTo`. A key from an environment variable is not saved, so Current sends it to whatever address the endpoint has.

Saving a key takes the lock file `current.lock` in the data folder for a moment, so the app and the MCP server do not undo each other's changes. If another program holds it for more than 10 seconds, Current reports that and changes nothing. If Current is killed while it saves a key, a file such as `secrets.1f0c….tmp` can stay. The next start or change removes it.

## The data folder

| File | What it is |
| --- | --- |
| `current.db` | The database: endpoints without their keys, spaces, simulations and results |
| `current.db-wal`, `current.db-shm` | Parts of the database while it is in use. Copy them along with it |
| `current.backup-v3.db` | A copy of the database, made before a new version of Current changed its format. The number is the format it has. Header values that are secret are taken out |
| `secrets.json` | API keys and header values |
| `current.lock` | Empty. Held while keys are saved or the database is upgraded |
| `current.log` | Technical details of problems, for finding out later what went wrong |

To go back to a backup, close Current, move `current.db` and the two files beside it to another folder, and rename the backup to `current.db`. Use the version of Current that made it, or a newer one. Current does not delete backups. You can, once you no longer need them.

`current.log` holds times, Current's own messages and what the system reported, such as “connection refused”. It never has what an endpoint said, and text that looks like a key is replaced by `[hidden]`. It stays below about 64 KB. Nothing sends it anywhere. Have a look at it before you share it, as a message can name your data folder.

On macOS and Linux, only your user account can read these files. A folder that Current creates is private as well. One that was there before keeps its permissions.

Where the folder is:

| System | Data folder |
| --- | --- |
| macOS | `~/Library/Application Support/Current` |
| Windows | `%APPDATA%\Current\data` |
| Linux | `~/.local/share/current` |
| Linux, Flatpak | `~/.var/app/io.github.thekozugroup.Current/data/current` |

Set the `CURRENT_DATA_DIR` environment variable to use another folder. The MCP server also accepts `--data-dir <path>`. The app and the server must use the same folder to see each other's endpoints and simulations.

## What leaves your computer

A run sends your question, background, factors, events, the generated people and their posts to the endpoint you chose. With a local server such as Ollama, those requests stay on your computer. Check the data terms of the service behind your endpoint before you paste confidential material.

## Timeouts and retries

Each attempt has a limit of 120 seconds by default, adjustable from 5 to 1,800 seconds per endpoint. Current makes up to four attempts when it meets a rate limit, a server error, a timeout or a lost connection. Requests to `localhost` skip the system proxy.

## When the test fails

Current says what went wrong in its own words and shows what the endpoint said apart from them, as a quote of up to 300 characters.

| Message says | What to check |
| --- | --- |
| Rejected the API key | The key, and that it belongs to this service |
| Did not find the URL or the model | The base URL and the model name |
| Could not reach the endpoint | That the server is running and the address is right |
| Did not reply in time | Raise the timeout or pick a faster model |
| Limiting requests | Lower **Requests at once** under Advanced, or try later |
| No credit left | Add credit to the account behind the key |
