# What Current measures

A simulation in Current produces three kinds of data: what each person said, how each
person rated the scenario at fixed points, and how people reacted to each other. Every
number on the Overview is computed from that data in Rust.

The model writes everything that is said, and some of what the numbers are built on:

- the people: names, occupations and short biographies, around traits drawn from the seed;
- the brief that everyone reads, and the statement they are asked about unless you wrote it;
- every answer, post and reason;
- the themes, and which theme each post belongs to;
- the groups for answers to open questions, and which group each answer belongs to;
- the written report.

Current computes every share, mean and change from that. The shares of themes and groups do
depend on how the model sorted the posts and answers. What it could not sort, or skipped, is left out of
these shares, and a warning says how much that is.

The written report may repeat numbers it was given. Current checks each number in digits
against the results: shares, percentages, changes and plain numbers. When one is not there, the
model is asked once more. Sentences that are still wrong are left out, and the report says how
many. The check shows that a number exists, not that it is used for the right thing. It does not
cover words such as “half” or “most”.

The app, the export and the MCP server round alike: a half goes away from zero, so 1 of 8 is 13%
and a fall of 12.5 points is −13.

This page defines each metric, gives its formula and says why it is there.

## When people are measured

| Point | Who is asked | What is recorded |
|---|---|---|
| Baseline | Every person, alone, before any discussion | First reaction, stance, sentiment, emotion, confidence, an answer to each choice and scale outcome |
| First answers asked twice (optional, on by default) | Every person, alone, a second time | The whole baseline poll again, with nothing changed. The stance is what is compared |
| Discussion rounds | The people active in that round | One action (post, reply, agree, disagree or pass) with stance, sentiment and emotion |
| Final poll | Every person, alone, after the last round | Stance, sentiment, emotion, confidence and every outcome, open ones included |

Baseline and final are asked the same way, privately, of everyone. That is what makes
them comparable. Stance is always measured toward one sentence, the proposition, which
Current derives from your question and shows at the top of the results.

Some cases change which answers the final numbers use, and the results say which one
applied:

| Case | Final numbers come from |
|---|---|
| A simulation with 0 rounds | The baseline. There is no discussion and no final poll, so change from baseline and minds changed are not reported. Open outcomes are asked at the baseline |
| A simulation with 0 rounds in which fewer than half the people gave a usable answer | The baseline of those who did. The run is marked as failed |
| A run in which fewer than half the people gave a usable answer in the final poll | Each person's last known view from the discussion. The run is marked as failed, and outcomes that are only measured in the final poll have no result |
| A run that was stopped, or failed, before enough people answered the final poll | The same: the last known views, or the first answers when no round had begun to give any. Outcomes and confidence have no final result, whatever round the run ended in, and show only their first answers |

An answer is usable when at least one thing in it is clear: the stance, sentiment, emotion,
confidence, a choice or a scale, or when it has text for an open outcome. An opinion in free
text alone is not enough. So a run in which no one says clearly where they stand completes
when their other answers are clear, and shows "no clear answers" for support.

Stance runs from −1 (strongly oppose) to +1 (strongly support). People answer with
labels such as "slightly oppose" and never see a number. Current maps the labels to numbers:

| Question | Labels and their values |
|---|---|
| Stance | strongly oppose −1, oppose −0.67, slightly oppose −0.33, neutral 0, slightly support 0.33, support 0.67, strongly support 1 |
| Sentiment | very negative −1, negative −0.5, mixed 0, positive 0.5, very positive 1 |
| Confidence | low 0.25, medium 0.5, high 0.85 |

So a mean confidence is a mean of three possible values, and not a percentage that people
gave. Three bands are used throughout. The mildest label on either side is inside its band,
so "slightly support" counts as support:

| Band | Stance |
|---|---|
| Support | above +0.2 |
| Neutral | −0.2 to +0.2 |
| Oppose | below −0.2 |

## How answers are read

People answer in words, and Current reads them with fixed rules, not with a model. An
answer counts in two cases:

1. It is a copy of one of the allowed values. Capitals, quotes, punctuation and the way an
   accented letter is typed do not matter. Signs do, in front and at the end and however the
   dash is typed: "+10%" is not "10%", and "Grade A−" is not "Grade A". A dot in front of a
   digit is a decimal point: ".5" is 0.5 and not 5.
2. It is such a copy with nothing around it but words from a short English list. Before a
   choice these are the words of phrases such as "I would say", "I think", "my final answer
   is" and "I would probably go with". After it they are words such as "probably",
   "definitely" and "is my answer".

When the options are one yes and one no, "yeah", "yep", "yup", "nope", "nah" and a few whole
phrases such as "no way" or "I would not" count as well. For a scale, the answer has to be
one number within the range. It is kept with two decimals when the range is 2 or less, as from
0 to 1, and otherwise with one.

Everything else is unclear: a sentence with a reason in it, two options at once, a shortened
option, or any "not" that is not part of the option. A wrong reading would be worse than
none, because a sentence can name an option to turn it down. In other languages only exact
copies are read, because the lists are English.

Someone whose answer is unclear or incomplete is asked once more, only for the parts that
are open. What was clear stays as it was. What is unclear after that is recorded as missing and
left out of the numbers. That goes for the stance as for everything else: the person's clear
answers count, whatever else they left open.

Leaving people out can turn a split into an agreement, so every result says who is behind
it: how many were asked, how many answers were clear, how many stayed unclear, how many
people gave no reply at all, and how many were not asked because the run ended first. When
those without a clear answer are at least 10% of these people, or at least as many as the gap between the first and the second option (for support:
between support and oppose), a warning names the question and its counts are marked as in
doubt. When nobody gave a clear answer, the warning says that there is no result. The same
rule marks the first answers, the numbers in the list of simulations and both sides of a
comparison.

Sentiment, tone and mean confidence have the same account, and one warning names those in
doubt. For sentiment the gap is the one between positive and negative, for tone the one
between the first and the second emotion. What is computed from the stance is marked when
support is in doubt: agreement, polarization, minds changed and the voice gap. Each segment
and each point of the opinion chart is judged by its own people. The lean of a theme is marked
when at least 10% of the people who raised it have no clear stance, and its mood when at least
10% of its posts have none behind them. The app, the export, the MCP server and the text the report
is written from all show these marks.

What is computed from no answers is shown as no answers or no data, not as 0. A change needs
clear answers on both sides.

Expect these second questions with models that like to explain themselves. An estimate says
how many calls they can add.

## The metrics

| Metric | Definition | Why it is there |
|---|---|---|
| Support | Share of people in the support band in the final poll, with the count, the change from baseline and a 95% interval | The direct answer to "does this land" |
| Opinion over rounds | Support, neutral and oppose shares after each round, with events marked. A person who was not active in a round keeps their last stance | Shows when opinion moved and what it moved after |
| Decisions | For each choice outcome, the share picking each option in the final poll and the change from baseline. For each scale outcome, the mean, median and distribution, see [Scales](#scales). For each open outcome, the answers grouped | These are the outputs you defined |
| Sentiment | Mean sentiment from −1 to +1, labelled very negative (≤ −0.6), negative (≤ −0.2), mixed (< 0.2), positive (< 0.6) or very positive | How the scenario feels, which can differ from whether people accept it |
| Sentiment shares | Share of people who feel positive (sentiment of +0.2 and above), neutral (between −0.2 and +0.2, without the ends) and negative (−0.2 and below), at the end and in the first answers. The limits are those of the label | Tells a mild mood that everyone shares from strong moods that cancel out |
| Tone | Share of people reporting each emotion: enthusiastic, hopeful, curious, neutral, skeptical, anxious, frustrated, angry | Separates, for example, anxious opposition from angry opposition |
| Agreement (`consensus`) | 1 − standard deviation of stance, limited to 0–1. Strong agreement from 0.8, broad agreement from 0.6, mixed views from 0.4, divided below. Computed for the final answers, and in the same way for the first answers and after each round | Whether the population holds one view |
| Polarization | 2 · p₊ · p₋ · (μ₊ − μ₋), where p₊ and p₋ are the support and oppose shares and μ₊ and μ₋ their mean stances. 0 when either side is empty, and no value when no one took a clear position. Low below 0.1, some below 0.3, high below 0.6, two camps from 0.6 | Tells "everyone is lukewarm" apart from "two camps" |
| Minds changed | People whose band in the final poll differs from their baseline band, divided by people with a clear stance both times. Not reported without any | How far discussion moved people |
| Answer noise | People whose band differs between the baseline and the same questions asked again | The change you get with no discussion at all. Minds changed means little unless it clearly exceeds this, see [Change and noise](#change-and-noise) |
| Core themes | One to three themes for fewer than 8 posts, three to five for fewer than 20, otherwise four to seven. That is what the model is asked for, and it can find fewer. Share is the number of distinct people who wrote about the theme divided by the number who wrote anything that could be sorted. Lean is the mean stance of those people | The reasons behind the numbers |
| Segments | Size, support, sentiment and most chosen option for each segment. Segments under 10 people show counts, not percentages | Who differs |
| Leading voices | Up to eight people ranked by 2 × replies received + agreements + 0.5 × disagreements, without what they did to their own posts. A person's share is that score divided by the scores of all people, listed or not | Who the conversation formed around. It measures attention, not persuasion |
| Notable posts | Up to five posts, see [Notable posts](#notable-posts) | What to read first |
| Voice gap | Support among people who posted during discussion minus support among all people | Whether the loud part of the population differs from the whole |
| Engagement | Posts, replies and reactions per round, and participation: people who posted, replied or reacted, divided by the people who were active in that round | How much the topic matters to this population |

## Change and noise

A model that answers the same question twice does not always say the same. Current asks the
first questions a second time to see how much answers vary without any discussion.

**Minds changed** is compared with this noise as a whole. Current claims an effect only when
the 95% interval of the difference between the two shares, calculated as in
[Comparing two simulations](#comparing-two-simulations), is above 0 and support is not in
doubt. Otherwise it says that the two cannot be told apart. That does not mean the discussion
had no effect: with few people, only a large one can be shown. With 28 people, 9 changed minds
against 3 of noise are not enough.

**Other changes since the first answers** are those of support, sentiment, each option, each
scale and the support of each segment. Here people who move in opposite directions cancel out.
Each person is compared with themselves twice, once with the first answer and once with the
repeated one. Answers that only vary go up as often as down, like the throws of a coin. The
change counts as beyond noise when, in both comparisons, more of those who moved went the way
of the change than a fair coin would explain (a two-sided sign test at 5%), and when neither
poll is in doubt. So 6 people who moved are enough when all went the same way, and 9 when one
went the other way.

Without the second asking, neither can be said, and the results leave it open. A run has many
such changes. About 1 in 20 can look like more than noise by chance.

## Differences between segments

The app names the segments with the most and the least support only when the gap between them is
wider than chance would make it:

```
p_most − p_least > f · √((p_most − l_most)² + (u_least − p_least)²)
```

Here `l` and `u` are the ends of the two 95% intervals, see [Intervals](#intervals). The widest of
many gaps is often large by chance, so `f` grows with the number of segments that have clear views.
It is the 95% point of the studentized range divided by the one for two segments:

| Segments | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `f` | 1 | 1.2 | 1.31 | 1.39 | 1.45 | 1.5 | 1.55 | 1.58 | 1.61 | 1.64 | 1.67 |

A narrower gap is shown as "No clear difference", and so is any gap when one of the two segments
is in doubt.

## Scales

The mean, the median and the change of a scale have two decimals when its range is 2 or less,
and otherwise one. The change is rounded once, from the exact means, so it can differ by one
in the last digit from what the two rounded means suggest. A change of less than half of the last
decimal is shown as no change.

The distribution has one column for each whole number when both ends are whole and the range is
above 2 and at most 20. Otherwise it has ten columns of the same width.

## Notable posts

First come the post with the most replies, the one with the most agreement and the one with
the most disagreement, then the posts with the next highest scores, up to five in all. The
score is the one of the leading voices, and responses of authors to their own posts do not
count. Among equals the higher score goes first, then the earlier post.

Each post is listed once, for the first of these reasons that holds. When the post with the
most replies also got the most agreement, no other post is named for agreement, unless it got
just as much. A post without any response is never listed.

Current does not say that a post changed minds. It knows who changed their view in a round,
but not which of the posts they read was the reason.

## Intervals

Headline shares come with a 95% Wilson interval:

```
(p + z²/2n ± z · √(p(1 − p)/n + z²/4n²)) / (1 + z²/n),  z = 1.96
```

With 24 people a share of 50% has an interval of about ±19 points. With 100 people it is
about ±10. The interval reflects the number of people only. It says nothing about how
closely simulated people match real people.

## Comparing two simulations

To test a variable, duplicate a simulation, change one factor and run both. The
comparison view reports the difference in support, in each shared choice option,
`Δ = p_B − p_A`, and in the mean of each shared scale, all with a 95% interval, and lists every
part of the setup that differs. A question that is not compared is named with the reason: it
asks for free text, only one run asks it, the kind of answer or the ends of the scale differ,
some options are in one run only, or a run has no final poll.

Seeds are listed separately. A duplicate keeps the seed of a run, while simulations that are
made one by one get different ones. The seed fixes what Current draws itself:

- the traits, the age range and the segment of each person, and how active they are;
- who follows whom;
- who is active in which round, and which posts they are shown;
- the order in which each person sees the options and labels.

It does not fix what the model writes: names, exact ages, biographies, posts and answers differ between
two runs with one seed. Two runs with the same setup and seed therefore show how much results
vary with the same mix of people. Different seeds add the draw of the people, and results can
vary more.

When no one gave a clear answer on one side, there is no difference to report. When a side is
not a final poll, the comparison says what its numbers are: the last round
of discussion or the first answers. Only the final polls of two completed runs with the same
setup show how much results vary from run to run.

The interval is Newcombe's hybrid score interval, built from the Wilson intervals
`(l_A, u_A)` and `(l_B, u_B)` of the two shares:

```
lower = Δ − √((p_B − l_B)² + (u_A − p_A)²)
upper = Δ + √((u_B − p_B)² + (p_A − l_A)²)
```

For a scale, `p` is the mean as a part of the range, from 0 to 1, and the variance of the answers
takes the place of `p(1 − p)` in the Wilson intervals. The result is multiplied by the range.
When every answer is at one end or the other, this is exactly the interval of a share.

A difference is called clear only when this interval excludes 0 and neither side is in doubt
because of missing answers, see [How answers are read](#how-answers-are-read): people who are
left out could change the difference, and the interval does not know about them. The comparison
says so, and it also says when a side is not the result of a completed run. When the result of
a side should not be used at all, see [Reliability](#reliability), the comparison says that
first and calls nothing clear.

The interval covers one kind of chance: which answers these people happened to give. It does not
cover that whole runs vary, for example because one persuasive post appears in one run and not in the
other. To check a clear difference, run each setup again and see whether it stays. And of
many differences, some stand out by chance: about 1 in 20 can be called clear although nothing
differs. The comparison says how many it made. The simpler
normal-approximation interval calls small differences clear too often at the sample
sizes a simulation uses, which is why it is not used here.

## Reliability

Each result carries a reliability section:

- coverage, which is the number of people behind the final numbers divided by the number
  you asked for. Below 80%, a warning says not to use the result;
- the share of steps that failed after every retry. A step is one answer of one person, the
  writing of one batch of people and so on, however many calls it took. The poll that gives the result
  has a rate of its own, so a failed poll does not disappear among the steps that worked. A warning comes when either is
  above 10%;
- mean confidence, from the labels low, medium and high. Rounds do not ask for it, so it has no
  value without a final poll;
- stance changes that people gave no reason for, which Current discards and counts;
- answers that stayed unclear after asking twice, see
  [How answers are read](#how-answers-are-read). A warning for the run as a whole comes when
  they are more than 5% of the questions in the private polls, and one for each question
  whose reading they could change;
- answers that equal the format example shown in the prompt, which means the model
  copied the example instead of answering. From two such answers that are at least 10% of all,
  a warning says not to use the result;
- variety warnings: a baseline with almost no spread in stance (standard deviation
  under 0.15), 95% or more of people picking the same option, or more than 20% of posts
  being near copies of earlier posts. The first two are not raised for a question that has a
  warning about missing answers;
- a warning when minds changed cannot be told apart from answer noise, or when the themes or
  the written report could not be produced.

Low coverage and copied examples make the whole result unusable. The other warnings concern
single numbers or how to read them.

## Limits

Current reports the reactions of simulated people. It does not forecast what real
people will do.

- Simulated people are built from short descriptions, not from interviews with real people.
  Published work finds that such simulated people reproduce real survey answers less accurately
  than ones built from long interviews, and that both fall short of how consistently
  real people repeat their own answers (Park et al., "Generative Agent Simulations of 1,000
  People", arXiv:2411.10109).
- The mix of people is set by Current and is no picture of a real population. In each segment,
  as many people are open to change as are not, give or take one. About a third each are
  barely, somewhat and directly affected. Six age ranges from 18 to 82, three levels of
  talkativeness and five ways of writing appear about equally often. Describe segments to say
  who your people are.
- Language models tend to produce less varied answers than real populations, to agree
  with each other more readily than people do, and to be more polite. Current reduces
  this (private polls, shuffled feeds with posts from outside a person's network, no
  visible tallies, randomised option order) but cannot remove it. High consensus is
  flagged as a possible artefact for this reason.
- Results depend on the model. The same simulation on two models can differ.

Use a run to find reasons, objections and segments worth testing with real people, and
to compare variants of a scenario under the same conditions.
