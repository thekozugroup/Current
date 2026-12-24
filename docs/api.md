# API

Everything Current can do goes through one function in the `current-core` crate:

```rust
pub async fn dispatch(route: &str, body: &str) -> Result<String, ApiError>
```

The desktop app calls it over its native bridge. The body and the reply are JSON. An
empty body counts as `{}`. The function can be awaited from any thread and any executor,
because the work happens on a runtime the crate owns. It never waits for a simulation to
finish: `simulations/run` starts the run and returns.

The types below live in [`src/api/types.ts`](../src/api/types.ts). Its `Routes` interface
maps each route name to `{ request, response }`.

## Routes

<!-- routes:start -->

| Route | Request | Response | What it does |
|---|---|---|---|
| `app/info` | `Empty` | `AppInfo` | Version, data folder and whether there is any data yet. |
| `app/sample/load` | `Empty` | `SampleLoaded` | Adds the sample space, or finds it when it is already there. |
| `app/runs/stop` | `Empty` | `RunsStopped` | Stops every run of this program, as `simulations/cancel` does, and returns once each has stored how it ended, after 5 seconds at most. For an app that is about to quit. |
| `library/read` | `LibraryRequest` | `Library` | Every space and simulation. With the `version` of an earlier answer, only what changed since. Cheap to poll. |
| `spaces/list` | `Empty` | `Array<Space>` | Every space, oldest first. |
| `spaces/create` | `SpaceCreate` | `Space` | Creates a space. |
| `spaces/update` | `SpaceUpdate` | `Space` | Renames a space or changes its notes. |
| `spaces/delete` | `IdRequest` | `Deleted` | Deletes a space with all its simulations. |
| `providers/presets` | `Empty` | `Array<ProviderPreset>` | Starting values for common endpoints. |
| `providers/list` | `Empty` | `Array<Provider>` | Every endpoint, oldest first. |
| `providers/create` | `ProviderDraft` | `Provider` | Adds an endpoint. |
| `providers/update` | `ProviderUpdate` | `Provider` | Changes an endpoint. |
| `providers/delete` | `IdRequest` | `Deleted` | Deletes an endpoint and its saved key. Results of past runs stay. |
| `providers/test` | `ProviderProbe` | `ProviderTestResult` | Asks a model for one word or, when none is chosen, checks the address and the key. Reports the time it took or the endpoint's error. |
| `providers/models` | `ProviderProbe` | `ModelList` | Asks an endpoint which models it offers for conversation, the newest first where it gives dates. Does not save them. |
| `simulations/list` | `SimulationListRequest` | `Array<SimulationSummary>` | Simulations of one space or of all, newest first. |
| `simulations/get` | `IdRequest` | `Simulation` | One simulation with its setup. |
| `simulations/create` | `SimulationCreate` | `Simulation` | Creates a draft. With an `externalKey` that is taken, returns that simulation instead. |
| `simulations/update` | `SimulationUpdate` | `Simulation` | Renames, moves or changes the setup of a simulation. New setup for a failed or cancelled one deletes its results and makes it a draft again. |
| `simulations/duplicate` | `SimulationDuplicate` | `Simulation` | Copies a setup into a new draft, keeping the statement and seed so both can be compared. |
| `simulations/delete` | `IdRequest` | `Deleted` | Deletes a simulation. Stops it first when it is running. |
| `simulations/run` | `RunRequest` | `RunState` | Starts a draft, or a failed or cancelled simulation again from the beginning. Returns at once. |
| `simulations/cancel` | `IdRequest` | `RunState` | Asks a run to stop. What was collected is kept. The status changes within seconds. |
| `simulations/progress` | `IdRequest` | `RunState` | Status, progress and cost of a run. Cheap to poll. |
| `simulations/results` | `IdRequest` | `Results \| null` | Every metric and the written report. Null until the first answers are in. |
| `simulations/graph` | `GraphRequest` | `Graph` | People with their position, follow links and the state of everyone at each point of the run. With `run` and `after`, only the points that came since. |
| `simulations/posts` | `PostsRequest` | `PostList` | Posts, filtered by round, author, theme or kind. |
| `simulations/agent` | `AgentRequest` | `AgentDetail` | One person with their views over time, posts and connections. |
| `simulations/estimate` | `EstimateRequest` | `Estimate` | Model calls and tokens a setup will need, head counts per segment, warnings, and what keeps it from running. |
| `simulations/compare` | `CompareRequest` | `Comparison` | Differences between two simulations, with intervals. |
| `simulations/export` | `ExportRequest` | `ExportedFile` | A Markdown report or a JSON file, as text for the caller to save. |
| `population/suggest` | `PopulationSuggest` | `SuggestedPopulation` | Segments that fit a question, suggested by the chosen model. |

<!-- routes:end -->

## Errors

```json
{
  "code": "invalid",
  "message": "Choose between 0 and 20 rounds.",
  "reason": null,
  "host": null,
  "fields": [{ "field": "config.rounds", "message": "Choose between 0 and 20 rounds.", "reason": null }],
  "remoteText": null
}
```

| Code | Meaning |
|---|---|
| `invalid` | The request has a problem. `fields` names each one, for example `config.outcomes[0].options` |
| `not_found` | The record or route does not exist |
| `conflict` | Not possible in the current state, such as starting a run twice, or the simulation changed since you read it |
| `provider` | The model endpoint failed or refused |
| `over_limit` | The run could send more requests to the endpoint than `maxCalls` allows. Nothing was started |
| `busy` | Another program has held the data folder for more than 10 seconds. Try again |
| `storage` | The data folder could not be read or written |
| `internal` | A bug in Current |

`reason` says more where a program may want to act on it, and is null otherwise. A field in
`fields` has one too. Branch on `code` and `reason`, never on a sentence.

| Reason | Meaning |
|---|---|
| `newer_data` | A newer version of Current saved the data |
| `disk_full` | There is no room left |
| `database_busy` | Another program wrote to the database for more than 10 seconds |
| `looks_like_key` | The field has a text that looks like a key |
| `parts_in_url` | The base URL has a user name, a password, a query or a fragment |
| `stored_key_new_host` | A stored key or header value would go to another host, or to the same one without encryption. `host` names it, `heldBack` what would go |
| `key_rejected` | The endpoint rejected the key |
| `timeout` | The endpoint did not reply in time |
| `endpoint_setup` | The address, the model or another setting of the endpoint is wrong, or nothing answers there. Another try fails the same way until somebody corrects it or starts the endpoint |
| `internal` | A run failed because Current could not use its data or because of a bug in it. The endpoint has nothing to do with it |
| `interrupted` | The program stopped before its run was finished, for example in a crash |
| `revision_changed` | The simulation is not as it was when you read it |
| `already_running`, `already_completed` | The simulation is running, or finished |

A simulation, its progress and a connection test have the same words in `errorReason`.

`message` is written for people and safe to show. It never contains a saved key or a saved
header value that is hidden, and it does not repeat a text that was refused because it looks
like a key.

**What the endpoint said** is in `remoteText`, up to 300 characters, or null when it said
nothing. `message` holds only Current's own words and is complete without it. Whoever runs
an endpoint decides what is in `remoteText`, so show it as a quote, and do not hand it to a
model as an instruction. The same field stands next to `error` in a connection test, a
simulation and its progress, and next to `message` in an entry of `reliability.issues`.

## Things worth knowing

**Testing an endpoint.** `providers/test` asks a model for one word. Without a model, here and
in the endpoint, it checks only the address and the key, and never picks a model itself.
`keyChecked` is false when the endpoint answers without a key as well, so that a wrong one
would go unnoticed. An endpoint can be saved without a test and without a model. Its
`missing` then has `test`, `model` or both. `testedAt` stays until the format, the address, the
key, its variable or a header changes, or until the endpoint rejects the key.
Settings that were tested before they are saved count as tested, and a run that got answers
counts as a test.

**Drafts and runs.** `simulations/create` and `simulations/update` accept an unfinished
setup and only reject values that are out of range. `simulations/run` checks that it is
complete. `simulations/estimate` tells beforehand: `problems` lists by field everything
`simulations/run` would refuse, and `ready` is true when there is nothing. It takes a setup
(`config`), the `id` of a saved simulation, or both when a saved one has unsaved changes.
No endpoint is asked, so a wrong key only shows when the run starts. In Rust,
`Core::check_setup` returns the same list. A completed simulation keeps its setup: use `simulations/duplicate` to change
something and run again. The copy keeps the statement and the seed, so
`simulations/compare` shows the effect of what you changed. `copiedFrom` has the id and the
current name of its original, or null once that is deleted.

**Quitting during a run.** A run lives in the program that started it. `ownRuns` of `app/info`
has the simulations that this program runs right now, so an app can ask first. Then
`app/runs/stop` ends them as `simulations/cancel` does and returns once each has stored how it
ended, after 5 seconds at most. Runs of the MCP server go on. A run that was cut off anyway
is shown as running for up to 90 seconds, then as `failed` with the reason `interrupted`, and
keeps what it had collected.

**Changing a stopped run.** New setup for a failed or cancelled simulation deletes what
that run collected and makes it a draft again, because old answers do not belong to a new
question. A new name or another space changes nothing else.

**Changes at the same time.** The app and the MCP server can open the same simulation.
`revision` goes up with every change to its name, setup or space, and each time a run
starts, which deletes what an earlier run collected. The reply to `simulations/run` has the
new one, so you can go on saving without loading the simulation again. Send the revision you read as `expectedRevision` with `simulations/update` or
`simulations/run`. If the simulation changed since, the reply is `conflict` and nothing is
written or started: load it again and repeat your change. Without `expectedRevision` the
last change wins. A run never starts on a setup other than the one that was checked: when
somebody saves another one in that moment, `simulations/run` answers `conflict`.

**Limiting a run.** A call is one request sent to the endpoint. `calls` in an estimate is
the plan: one call for each step.
`secondQuestionCalls` is the most that asking unclear answers again can add, one for each
person in each poll, one for each person online in a round, one for the brief and one for the
report.
`maxCalls` in an estimate is the upper bound without retries, whatever the model replies:
every step asked twice, all people written twice and everyone online posting in every
round. A request that fails or gets no answer is sent again up to three times. When the
endpoint limits how many requests it takes, the whole run slows down, and a request that was
refused for that is sent again up to nine times. Every one of these counts as a call too.

Send a limit as `maxCalls` with `simulations/run`. It works twice. The run starts only if the
estimate's `maxCalls` for the setup that would run is not above it. Otherwise the reply is
`over_limit`, with both numbers, so a limit equal to `calls` is always too low. And the run
never sends more requests than that. When it has sent that many and needs another one, it
ends as `failed`, says so in `error` and keeps what it has. Retries count against the limit,
so a run on an endpoint that fails often can stop there although its estimate fits. Without
`maxCalls` there is no limit.

**What a run has sent.** `usage.calls` counts each request before it is sent, also those
that fail, are repeated, or are cut off because the run is stopped. It is written to the
database each time, so it is never too low, even when Current is killed in the middle of a
run. It can be higher than the number of requests that arrived, for two reasons. A request
that fails before it reaches the endpoint, for example because the connection was dead, is
counted too, so the count is higher by one for each such failure. And when a run is stopped,
requests can have been counted that had not left yet, at most `concurrency`. What cannot be
counted, because the database cannot be written, is not sent, and the run ends as `failed`.

**Creating once.** Send an `externalKey` of up to 128 characters with
`simulations/create` when a request may be repeated. If a simulation with that key exists,
it is returned as it is and nothing is created. `simulations/duplicate` takes one for the
copy in the same way. The key is unique in the data folder, and
deleting the simulation frees it. In Rust, `Core::simulation_by_key` looks one up,
`Core::find_or_create_simulation` also says whether the simulation is new, and
`Core::find_or_create_space` does the same for a space with an exact name. Space names are
not unique: when several spaces have that name, it fails with `conflict`.

**The statement.** When `proposition` is empty, the model writes the statement people are
asked about. It is told not to name factor values, so that the same statement fits a copy
with other values. If a value did get in and you change that factor, the statement is
cleared and written again at the next run. A new question clears it as well. A statement you
wrote is never cleared. `simulations/estimate` warns when it was written for another
question or mentions the old value of a factor. Send `id` along with the setup to get that
warning before saving.

**Unknown fields and limits.** A field the API does not know is refused, and `fields` names
it. Texts have limits too, in characters and for routes and typed methods alike:

| Text | Limit |
|---|---|
| Name of a space / its description | 80 / 2,000 |
| Name of a simulation / `externalKey` | 120 / 128 |
| Question | 2,000 |
| Statement | 240 |
| Background | 200,000, of which the first 12,000 are used |
| Factor: name / value / note | 120 / 500 / 1,000 |
| Segment: name / description | 80 / 1,000 |
| Outcome: question / option / scale label | 1,000 / 200 / 100 |
| Event | 2,000 |
| `population/suggest`: `question` / `context` / `audience` | 2,000 / 200,000 / 1,000 |
| Name of a model, anywhere | 200, and 2,000 names in the list of an endpoint |
| Endpoint: name / base URL | 80 / 2,000 |
| Header: name / value | 100 / 8,000, and 32 headers |
| `apiKey` / `apiKeyEnv` | 8,000 / 64 |

**Keeping the lists up to date.** The MCP server adds and runs simulations too, so an app has
to ask now and then. `library/read` answers with every space and simulation, and a `version`.
Send that back as `since` and the answer has only what changed: put `simulations` in by id,
and replace all spaces when `spaces` is not null. After something was deleted, `whole` is true
and `simulations` replaces what you had. When nothing changed, the answer has no simulation
and costs a single row, however long the list is. Keep the newest `version` either way.

**Following a run.** Poll `simulations/progress` about once a second. `status` goes from
`running` to `completed`, `failed` or `cancelled`. `simulations/results`,
`simulations/graph` and `simulations/posts` work during a run too and show what is there
so far. `simulations/results` is `null` until the first answers are in.

**Following the graph.** Each round adds one frame to `simulations/graph`, and frames do not
change. Send `run` of the graph you have and the number of its frames as `after`. The answer
has the later `frames` to add at the end, and its lists of people, positions, segments and
links are empty. When its `after` is 0 it is a whole graph to put in place of yours, because
the simulation ran again.

**When the final poll fails.** If fewer than half of the people answer it, the run ends as
`failed` and `error` says how many did. The results stay readable: `finalSource` is
`lastRound`, support and mood come from the last round of discussion, and outcomes, which
only the poll measures, have only their `baseline` fields: `latest`, `top`, `mean`, `exactMean`,
`spread`, `median`, `change` and `responses` are `null`, counts are 0, and `topDecision` of the
segments and `meanConfidence` are `null` too. The same holds for a run that was stopped, in
whatever round. If no one had answered in a round yet, `finalSource` is `baseline`. A run with 0 rounds
has no final poll and ends with its first answers, which need half of the people as well:
otherwise it is `failed`, and `finalSource` is `baseline`.

**Failures.** `reliability.failedCallRate` is the share of steps that failed after every
retry, out of `usage.steps`. A step is one answer of one person, the writing of one batch of people
and so on, however many calls it took. `reliability.failedPollRate` is the share of people whose
answer failed in the poll that gives the result, so a poll in which nothing worked reads as
1 even when the rest of the run was fine. A reply with an unclear answer in it is no failed
step.

**No data.** What is computed from no answers is `null`, never 0. That goes for means
(`sentiment`, `meanSentiment`, `meanStance`, `lean`, `meanConfidence`, and with it `label`
and `sentimentLabel`), for every `change` and `supportChange` with no clear answers on one
side, for `delta`, `low` and `high` in a comparison, for `score` of consensus and
polarization, `baselineSpread`, `mindsChanged`, `voices.gap` and the `participation` of a
round no one was online in. `mindsChanged.overNoise` is `null` without answers asked twice. `stance` is `null` for someone who never took a clear position,
also on a post, a quote and in the graph. `themes.otherPosts` is `null` when posts were not
sorted. `headline` is `null` until the run is over. A share of no one has `total` 0: show it as "no answers", not as 0%.

**Who is behind a number.** `support.responses` and `responses` of every decision say, for
the poll that gives the result, how many people were `asked`, how many gave a `clear` answer
to that question, how many replied but stayed `unclear` after the second question, and how
many gave `noReply`. The three add up to `asked`. `notReached` counts the people a stopped run
did not get to, on top of `asked`. `baselineResponses` has the same for the
first answers. Shares and means cover the clear answers only. `responses` of a decision is
`null` when its poll did not give a result (`finalSource` is `lastRound`); for support it
then counts who ever took a clear position. When those without a clear answer, with
`notReached`, are at least 10% of `asked` and `notReached` together, or at least as many as lie between the first and the second option (for support: between support and
oppose), `inDoubt` is true and a `missingAnswers` warning names the question. Its
`outcomeId` is `null` for support. When `clear` is 0, the warning says that there is no
result, because there is no share or mean to doubt. The question then gets no
`nearUnanimous` warning. `inDoubt` is there wherever the counts are, also for the first
answers, which have no warning of their own. The list of simulations has `supportResponses`
and `topDecisionResponses` beside its numbers, which are `null` for runs from before they
were stored with `inDoubt`. `sentimentResponses` is there too. `topDecision` is about the first
`choice` question. When it is `null` and `clear` in `topDecisionResponses` is above 0, options
tied.

The same counts are in `sentiment.responses`, `sentiment.baselineResponses`,
`sentiment.emotionResponses`, `reliability.confidenceResponses`, `responses` and
`sentimentResponses` of every entry of `segments` and `opinion`, and `responses` of the
`segments` of a decision. One `missingMood` warning covers mood, emotion and confidence.
Numbers made from the stance only carry the verdict: `inDoubt` in `consensus`, `polarization`,
`mindsChanged` and `voices.gap`, and `leanInDoubt` and `sentimentInDoubt` in a theme.

**What could not be sorted.** When the model gives no usable reply for some posts or answers,
or skips some in its reply, they are left out of the shares. `themes.unsortedPosts` counts the
posts. `unsorted` of an open question counts the answers, whose texts are in `ungrouped`. Each
comes with an `unsortedText` warning. Posts that fit no theme are `themes.otherPosts` and not counted
there. `ungrouped` can also have answers that are not counted: all of them when no answer was
grouped, and in a run of an earlier version those that fit no group.

**The report.** `report.leftOut` is the number of sentences left out because the model stated
numbers that the results do not have.

**A run that cannot be saved.** When a run is over and its end cannot be stored yet, `status` is
still `running`, `endUnsaved` is true and `error` says why. Current keeps trying until it
works.

**A result that must not be used.** Every warning has `unusable`. It is true for
`copiedExample` and `lowCoverage` (fewer than 80% of the people). Say these above the numbers.

**Changes and noise.** `mindsChanged.overNoise` is the share of changed minds minus the noise,
with its 95% interval. `detectable` is true only when that interval is above 0 and the result
is not `inDoubt`. When it is false, the two cannot be told apart, which is not the same as no
effect. `changeBeyondNoise` says the same of the `change` beside it, in `support`,
`sentiment`, each option and each scale, and `supportChangeBeyondNoise` in `segments` and in
the list of simulations. It is `null` without a change or when first answers were not asked
twice. How both are calculated is in
[What Current measures](metrics.md#change-and-noise).

**Unusable.** `unusable` in the `headline` of a simulation says, also in lists, what the warnings
of its results say: `true` means that the result should not be used at all. It is `null` when
that is not known, in runs from before it was stored.

**Scales.** `decimals` of a scale is 2 when its range is 2 or less, otherwise 1. `mean`,
`median`, `baselineMean`, `change` and the means of the segments have that many. `change` is
rounded once, so show it as it is and do not subtract the two means. 0 is no change.
`exactMean` and `spread` (standard deviation) are for calculations.

**Mood, voices and posts.** `sentiment` has `positive`, `neutral` and `negative` as shares of
the people who said how they feel at the end, and `baseline` with the same three for the first
answers. Each is `null` when no one did. `opinion[].consensus` is the agreement at that point,
in the shape of `consensus`: its `score` is `null` when no one took a clear position, and the
last point equals `consensus`. `voices.top` has up to eight people. `share` is their part, from
0 to 1, of the scores of everyone, so it needs no further arithmetic. `notablePosts` has up to
five posts that others responded to, in this order: `reason` is `mostReplies`, `mostAgreement`,
`mostDisagreement` or `nextByScore`. The first three hold for the whole run. The list is empty
when no one responded to anyone. The formulas are in [What Current measures](metrics.md).

**Unclear answers.** An answer is read when it is a copy of one of the allowed values, or a
copy with nothing around it but words from short English lists, such as "I would say".
Capitals, punctuation and the way accents are typed do not matter. For a choice between a
yes and a no, a few other words for them count too. Everything else, such as a sentence
that explains a choice, is unclear, and that person is asked once more for just the parts
that are open. What is still unclear counts as missing, the stance included, and the rest of
the reply counts. `reliability.unclearAnswers` has the total for the run. The
`unclearAnswers` warning looks at the private polls only, and comes when more than 5% of
their questions stayed unclear. See [What Current measures](metrics.md#how-answers-are-read).
`reliability.copiedExamples` counts replies that only repeat the format example. With many
of those, a `copiedExample` warning says not to use the result.

**Comparing.** `simulations/compare` lists every part of the setup that differs, the
statement included. `seeds` is separate because it is no difference in setup: a duplicate
keeps the seed of its original, others have their own. What a seed fixes is in
[What Current measures](metrics.md#comparing-two-simulations). `decisions` has the shared
choices and `scales` the shared scales with both means, `delta`, `low`, `high` and `clear`.
`notCompared` names every other question, with a `reason` and the same as a sentence in
`message`. `clear` means that the 95% interval of a difference (Newcombe's hybrid score interval)
leaves out 0, that neither side is `inDoubt` and that neither is unusable. `unusable` says
which side is. `clear` covers chance among the people of the two runs and not that whole runs
vary, and some of many differences are clear by chance. `chanceNote` says so when anything is
clear, and `differences` is how many there are. `caveat` says why the difference in support
needs care: `missingAnswers` when a side is in doubt, otherwise `partialRun` when a side is
not the result of a completed run, otherwise `null`. Each entry of `decisions` and
`scales` has a `caveat` of its own. `partialRun` leaves `clear` as it is. `note` says how to read the
result, and names support and each question where the people without a clear answer could
explain the difference. When a side is not a final poll, it names where the numbers of each side come from,
and it calls a difference variation between runs only for the final polls of two completed
runs with the same setup.

**Drawing the graph.** `layout` in `simulations/graph` has a position for every person, from
0 to 1 in both directions, and their number of followers. People of one segment are
together. The positions belong to the simulation and never change. They are made for an
area half as wide again as it is high, such as 900 by 600: at that size no two people are
less than 20 pixels apart.

**Several processes.** The app and the MCP server share one database. Each can follow and
cancel runs the other started. A run whose process disappeared is marked as failed after
a short while.

**API keys.** `providers/create` and `providers/update` accept `apiKey` or the name of an
environment variable in `apiKeyEnv`. A saved key wins over the variable. Keys are kept in
`secrets.json` in the data folder, readable only by you on macOS and Linux, and no route
returns them. `keySource` tells where a key comes from. A variable that holds an unexpanded
placeholder such as `${OPENAI_API_KEY}` counts as unset. `apiKeyEnv` has to be a name:
letters, digits and underscores, not starting with a digit.

**Keys in the wrong field.** `name`, `apiKeyEnv` and the names of `headers` are refused when
they look like a key. In `baseUrl`, `defaultModel`, `models` and the header values that are
shown, a known kind of key is refused. Another long mix of letters and digits can be an id,
so it is saved, and `warning` says so for as long as it is there. The ids of accounts and
resources that belong in the address of a known service bring no warning. A refused text is
not repeated in the error and not saved. `baseUrl` takes no user name, password, query or
fragment. See [Where keys are stored](providers.md#where-keys-are-stored) for what is
guaranteed and what is not recognised. Saving, changing or deleting an endpoint waits up to
10 seconds for another program that is doing the same, then fails with `busy`.

**Extra headers.** Every header value is treated like a key: it is kept in `secrets.json`,
reads `[hidden]`, and sending `[hidden]` back keeps the stored value. Only the values of
`anthropic-beta`, `anthropic-version`, `http-referer`, `openai-organization`,
`openai-project`, `user-agent` and `x-title` are shown. Two headers that differ only in
capitals are refused, and so is a name with a space, a colon or another character that a
header's name cannot have.

**Where a key goes.** Redirects are not followed, so a key only reaches the address you
entered. `remoteText` has the address the endpoint pointed to. Plain `http://` is allowed
for model servers on a local network, and `warning` in an endpoint and in a test result says
what is sent to another machine without encryption: the key, secret headers or only the prompts.
`warnings` has its parts, each with a `reason`: `unencrypted` or `looks_like_key`. A stored
key does not follow a new base URL to another host or port, or from `https` to `http`.
`providers/update`, `providers/test` and `providers/models` then fail with the reason
`stored_key_new_host`, and nothing is saved or sent. To allow it, send the request again with
`sendKeyTo` set to the `host` of the error, which starts with `http://` when nothing sent
there is encrypted.
`heldBack` says what that sends: `key`, `headers` or `both`. A
reply larger than 4 MB is refused.

**Connection tests.** `providers/test` and `providers/models` take a saved endpoint
(`id`), unsaved form values (`draft`), or both, in which case the draft goes on top. A
failed test is a normal reply with `ok: false`, the reason in `error` and the endpoint's own
words in `remoteText`.

**Shares.** Every share comes as `{ count, total, share, low, high }`. `share` runs from
0 to 1, `low` and `high` are a 95% Wilson interval. The interval covers sample size only.
It says nothing about how close simulated people are to real ones.

**Data folder.** `app/info` returns it. Set `CURRENT_DATA_DIR` to use another one.

## Using it from Rust

`current_core::Core` has the same operations as typed methods, without JSON:

```rust
let core = Core::global()?;
let state = core.run_simulation(&id)?;
let done = core.wait(&id, |state| eprintln!("{}", state.progress.message)).await?;
let results = core.results(&id)?;
```

## Changing the API

Routes are listed once, in `crates/current-core/src/api/mod.rs`. The TypeScript types and
the table above are generated from there:

```sh
cargo run -p current-core --example export_types
```

To check that both are up to date without writing anything, which `cargo test` also does:

```sh
cargo run -p current-core --example export_types -- --check
```

## Trying a real endpoint

```sh
CURRENT_TEST_BASE_URL=http://localhost:11434/v1 CURRENT_TEST_MODEL=llama3.1 \
  cargo run -p current-core --example simulate
```

Set `CURRENT_TEST_API_KEY` when the endpoint needs a key, and `CURRENT_TEST_KIND=anthropic`
for the Anthropic protocol.
