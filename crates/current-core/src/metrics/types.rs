//! Shapes of computed results. Shares are fractions from 0 to 1.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    model::{Band, Emotion, Issue, SimulationStatus, Stage, Usage},
    report::Report,
};

/// A share with its count and a 95% Wilson interval. The interval reflects sample size
/// only. It says nothing about accuracy against real people.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    /// How many.
    pub count: u32,
    /// Out of how many.
    pub total: u32,
    /// `count / total`, or 0 when there is no one.
    pub share: f64,
    /// Lower end of the interval.
    pub low: f64,
    /// Upper end of the interval.
    pub high: f64,
}

impl Share {
    /// The share, or `None` when there is no one it could be a share of.
    pub fn known(&self) -> Option<f64> {
        (self.total > 0).then_some(self.share)
    }
}

/// What came back from the people who were asked a question. `clear`, `unclear` and
/// `no_reply` add up to `asked`. Shares and means cover the clear answers only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Responses {
    /// People who were asked.
    pub asked: u32,
    /// Those whose answer could be read.
    pub clear: u32,
    /// Those who replied, but gave no clear answer to this question, even when asked twice.
    pub unclear: u32,
    /// Those without a reply, or with one that could not be read at all.
    pub no_reply: u32,
    /// People of this run who were not asked, because it stopped first. Not part of `asked`.
    #[serde(default)]
    pub not_reached: u32,
    /// Whether the people without a clear answer could change how the result reads: with
    /// those not reached, they are at least a tenth of everyone, or at least as many as lie
    /// between the first and the second option, for the statement between support and oppose.
    /// In the poll that gives the result, a question in doubt has a `missingAnswers` warning,
    /// and mood, emotion or confidence in doubt a `missingMood` one.
    pub in_doubt: bool,
}

impl Responses {
    /// People without a clear answer.
    pub fn missing(&self) -> u32 {
        self.unclear + self.no_reply
    }

    /// Everyone who is not behind the result: [`Self::missing`] and those not reached.
    pub fn left_out(&self) -> u32 {
        self.missing() + self.not_reached
    }

    /// Everyone who could have been behind the result.
    pub fn people(&self) -> u32 {
        self.asked + self.not_reached
    }
}

/// [`Responses`] in the two simulations of a comparison. Null where a side has no result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponsesPair {
    /// First simulation.
    pub a: Option<Responses>,
    /// Second simulation.
    pub b: Option<Responses>,
}

/// Where the final numbers come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FinalSource {
    /// The private poll after the last round.
    Poll,
    /// The last known view of each agent, because the run stopped before the poll.
    LastRound,
    /// The first answers, because there was no discussion.
    Baseline,
}

/// Agents by stance band.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Bands {
    /// Stance above +0.2.
    pub support: Share,
    /// Stance from -0.2 to +0.2.
    pub neutral: Share,
    /// Stance below -0.2.
    pub oppose: Share,
    /// Mean stance, -1 to 1. Null when there is no one.
    pub mean_stance: Option<f64>,
}

/// How the population stands on the proposition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    /// Final view.
    pub latest: Bands,
    /// First view, before discussion.
    pub baseline: Bands,
    /// Change in the support share, for example 0.12 for 12 points more. Null without
    /// a discussion, or when no one gave a clear answer at the start or at the end.
    pub change: Option<f64>,
    /// Whether the change is more than answers that vary when a question is asked twice:
    /// compared with the first answers and with the repeated ones, more of those who moved went
    /// this way than a fair coin would explain. False when either poll is in doubt. Null when
    /// first answers were not asked twice, or without a change.
    pub change_beyond_noise: Option<bool>,
    /// How many of the people asked are behind `latest`. After a discussion without a
    /// final poll, someone counts as clear when they ever took a clear position.
    pub responses: Responses,
    /// The same for `baseline`.
    pub baseline_responses: Responses,
}

/// One point of the opinion chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OpinionPoint {
    /// When. `final` is the private poll, drawn after the last round.
    pub stage: Stage,
    /// Round number. 0 for the baseline.
    pub round: u32,
    /// Label for the axis.
    pub label: String,
    /// Agents by band. Agents who were not active keep their last view.
    pub bands: Bands,
    /// Mean sentiment, -1 to 1. Null when no one gave a clear one.
    pub mean_sentiment: Option<f64>,
    /// How many people are behind `bands`, and so behind `consensus`. In a round, someone
    /// counts as clear when they ever took a clear position.
    pub responses: Responses,
    /// The same for `mean_sentiment`.
    pub sentiment_responses: Responses,
    /// Whether people agree with each other at this point. The last point has the same
    /// values as `consensus` of the results.
    pub consensus: Score,
    /// News that arrived at the start of this round.
    pub events: Vec<String>,
}

/// How one option of a `choice` did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OptionResult {
    /// Option text.
    pub option: String,
    /// Final share. Null when the run ended before enough people answered the final poll:
    /// the discussion does not ask this question, so there is no newer answer than the
    /// first one.
    pub latest: Option<Share>,
    /// First share.
    pub baseline: Share,
    /// Difference. Null without a discussion or a final share, or when no one gave a clear
    /// answer on one side.
    pub change: Option<f64>,
    /// Whether the change is more than answers that vary when a question is asked twice:
    /// compared with the first answers and with the repeated ones, more of those who moved went
    /// this way than a fair coin would explain. False when either poll is in doubt. Null when
    /// first answers were not asked twice, or without a change.
    pub change_beyond_noise: Option<bool>,
}

/// How one segment answered an outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SegmentAnswer {
    /// Segment id.
    pub segment_id: String,
    /// Segment name.
    pub segment_name: String,
    /// Agents in it who answered. 0 when there was no final poll, see
    /// [`OptionResult::latest`].
    pub total: u32,
    /// For a `choice`: agents per option, in the order of `options`. Empty for a `scale`.
    pub counts: Vec<u32>,
    /// For a `scale`: mean value. Null for a `choice` or when no one answered.
    pub mean: Option<f64>,
    /// How many people of the segment are behind these numbers. Null when no poll that asks
    /// this gives the result.
    pub responses: Option<Responses>,
}

/// Column of a histogram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    /// Lowest value in the column.
    pub from: f64,
    /// Highest value in the column.
    pub to: f64,
    /// Agents in it.
    pub count: u32,
}

/// Something an agent said, with its source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    /// Who said it.
    pub agent_id: String,
    /// Their name.
    pub agent_name: String,
    /// Text.
    pub text: String,
    /// Post it comes from. Null for private answers.
    pub post_id: Option<String>,
    /// Round of the post. Null for private answers.
    pub round: Option<u32>,
    /// The speaker's stance at the time. Null when they had not taken a clear one.
    pub stance: Option<f64>,
}

/// Similar answers to an open question.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AnswerGroup {
    /// What they have in common.
    pub label: String,
    /// Share of the answers that could be sorted.
    pub share: Share,
    /// Up to three examples.
    pub quotes: Vec<Quote>,
}

/// Result of one outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Decision {
    /// Result of a `choice`.
    Choice {
        /// Outcome id.
        outcome_id: String,
        /// The question.
        prompt: String,
        /// Options in the order they were defined.
        options: Vec<OptionResult>,
        /// Most chosen option. Null for a tie, when no one answered or without a final
        /// poll.
        top: Option<String>,
        /// By segment. Empty without segments.
        segments: Vec<SegmentAnswer>,
        /// How many of the people asked are behind the final numbers. Null when there was no
        /// poll that asked this and gives the result.
        responses: Option<Responses>,
        /// The same for the first answers.
        baseline_responses: Option<Responses>,
    },
    /// Result of a `scale`.
    Scale {
        /// Outcome id.
        outcome_id: String,
        /// The question.
        prompt: String,
        /// Lowest possible value.
        min: f64,
        /// Highest possible value.
        max: f64,
        /// Decimals of every answer, mean and change on this scale: 2 when the range is 2 or
        /// less, otherwise 1. A change that rounds to 0 is none.
        decimals: u32,
        /// What the lowest value means.
        min_label: Option<String>,
        /// What the highest value means.
        max_label: Option<String>,
        /// Agents behind the final answers. 0 when there was no final poll.
        answered: u32,
        /// Final mean. Null when no one answered or there was no final poll.
        mean: Option<f64>,
        /// Final median. Null when no one answered or there was no final poll.
        median: Option<f64>,
        /// Final mean with four decimals, for calculations. Null like `mean`.
        exact_mean: Option<f64>,
        /// How far the final answers are apart: their standard deviation. Null like `mean`.
        spread: Option<f64>,
        /// First mean. Null when no one answered.
        baseline_mean: Option<f64>,
        /// Difference between the means, rounded once. Null without a discussion or a final
        /// mean.
        change: Option<f64>,
        /// Whether the change is more than answers that vary when a question is asked twice:
        /// compared with the first answers and with the repeated ones, more of those who moved went
        /// this way than a fair coin would explain. False when either poll is in doubt. Null when
        /// first answers were not asked twice, or without a change.
        change_beyond_noise: Option<bool>,
        /// Final answers by value.
        distribution: Vec<Bin>,
        /// By segment. Empty without segments.
        segments: Vec<SegmentAnswer>,
        /// How many of the people asked are behind the final numbers. Null when there was no
        /// poll that asked this and gives the result.
        responses: Option<Responses>,
        /// The same for the first answers.
        baseline_responses: Option<Responses>,
    },
    /// Result of an `open` question.
    Open {
        /// Outcome id.
        outcome_id: String,
        /// The question.
        prompt: String,
        /// Agents who answered.
        answered: u32,
        /// Similar answers together, largest first.
        groups: Vec<AnswerGroup>,
        /// Answers that are in no group. All of them when grouping did not run.
        ungrouped: Vec<Quote>,
        /// How many of `ungrouped` could not be sorted, because the model gave no usable
        /// reply for them or skipped them. The shares of the groups leave them out. The others
        /// are there because grouping did not run, or because they fit no group, which only
        /// runs of an earlier version can say.
        unsorted: u32,
        /// How many of the people asked are behind the final numbers. Null when there was no
        /// poll that asked this and gives the result.
        responses: Option<Responses>,
        /// The same for the first answers. Null after a discussion, because only the
        /// last poll asks open questions.
        baseline_responses: Option<Responses>,
    },
}

/// One emotion's part of the mix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EmotionShare {
    /// Emotion.
    pub emotion: Emotion,
    /// Agents who feel it most.
    pub share: Share,
}

/// People by how they feel. The limits are those of the sentiment label, so one person
/// alone has the label of their group.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Moods {
    /// Sentiment of +0.2 and above.
    pub positive: Share,
    /// Sentiment between -0.2 and +0.2, without the ends.
    pub neutral: Share,
    /// Sentiment of -0.2 and below.
    pub negative: Share,
}

/// Mood of the population.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Sentiment {
    /// Final mean, -1 to 1. Null when no one gave a clear answer.
    pub mean: Option<f64>,
    /// First mean. Null when no one gave a clear answer.
    pub baseline_mean: Option<f64>,
    /// `Very negative`, `Negative`, `Mixed`, `Positive` or `Very positive`. Null without a
    /// mean.
    pub label: Option<String>,
    /// People who feel positive, +0.2 and above, among those with a clear answer. Null
    /// when no one gave one, like `neutral` and `negative`.
    pub positive: Option<Share>,
    /// People between -0.2 and +0.2, without the ends.
    pub neutral: Option<Share>,
    /// People who feel negative, -0.2 and below.
    pub negative: Option<Share>,
    /// The same three for the first answers. Null when no one gave a clear one.
    pub baseline: Option<Moods>,
    /// Whether the change of the mean since the first answers is more than answers that vary,
    /// see [`Support::change_beyond_noise`].
    pub change_beyond_noise: Option<bool>,
    /// How many people are behind the mean and the shares, like [`Support::responses`]. The
    /// gap that counts is the one between positive and negative.
    pub responses: Responses,
    /// The same for the first answers.
    pub baseline_responses: Responses,
    /// All eight emotions, from most positive to most negative.
    pub emotions: Vec<EmotionShare>,
    /// How many people are behind the emotions. The gap that counts is the one between the
    /// first and the second.
    pub emotion_responses: Responses,
}

/// A 0 to 1 score with words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    /// Value, 0 to 1. Null when no one took a clear position.
    pub score: Option<f64>,
    /// Short label. `No clear answers` without a value.
    pub label: String,
    /// How to read it, when it needs care.
    pub note: Option<String>,
    /// Whether people without a clear position could change it, see
    /// [`Responses::in_doubt`].
    pub in_doubt: bool,
}

/// Agents who went from one band to another. Includes those who stayed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    /// Band before discussion.
    pub from: Band,
    /// Band at the end.
    pub to: Band,
    /// How many.
    pub count: u32,
}

/// A difference with its 95% interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Difference {
    /// The difference.
    pub delta: f64,
    /// Lower end of the interval.
    pub low: f64,
    /// Upper end of the interval.
    pub high: f64,
}

/// Whether discussion changed views.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MindsChanged {
    /// Agents whose final band differs from their first one, among those with both.
    pub changed: Share,
    /// Agents whose band differed when the first question was simply asked twice.
    /// Null when first answers were not asked twice.
    pub noise: Option<Share>,
    /// `changed - noise` with its interval (Newcombe's hybrid score interval). Null when
    /// noise is unknown.
    pub over_noise: Option<Difference>,
    /// Whether the change is larger than the noise: the interval of `over_noise` is above 0
    /// and the result is not `in_doubt`. False also means that the two cannot be told apart.
    /// Null when noise is unknown.
    pub detectable: Option<bool>,
    /// Whether people without a clear position, at the start or at the end, could change
    /// this.
    pub in_doubt: bool,
    /// Movement between bands. Always nine entries.
    pub flows: Vec<Flow>,
    /// One sentence on how to read it.
    pub note: String,
}

/// A topic people wrote about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ThemeResult {
    /// Theme id, usable as a filter for `simulations/posts`.
    pub id: String,
    /// Short title.
    pub title: String,
    /// One sentence on what was said.
    pub summary: String,
    /// People who wrote about it, among everyone with a post that could be sorted. People
    /// can be in several.
    pub authors: Share,
    /// Number of posts.
    pub posts: u32,
    /// Mean stance of those authors. Shows whether it is a reason for or against. Null
    /// when none of them has a final view.
    pub lean: Option<f64>,
    /// Whether at least a tenth of those authors have no clear stance.
    pub lean_in_doubt: bool,
    /// Mean sentiment of its posts, from the authors' mood when they wrote. Null when none
    /// of them gave a clear one.
    pub sentiment: Option<f64>,
    /// Whether at least a tenth of the posts have no clear mood behind them.
    pub sentiment_in_doubt: bool,
    /// Up to three posts, from different people.
    pub quotes: Vec<Quote>,
}

/// All themes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Themes {
    /// Largest first.
    pub items: Vec<ThemeResult>,
    /// Posts that fit no theme, shown as "Other". Null when posts were not sorted.
    pub other_posts: Option<u32>,
    /// Posts that could not be sorted, because the model gave no usable reply for them or
    /// skipped them. Not part of `otherPosts`. 0 when no post was sorted, see there.
    pub unsorted_posts: u32,
}

/// A segment's most chosen option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TopDecision {
    /// Which outcome.
    pub outcome_id: String,
    /// Option text.
    pub option: String,
    /// Share who chose it.
    pub share: Share,
}

/// One segment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SegmentResult {
    /// Segment id.
    pub id: String,
    /// Name.
    pub name: String,
    /// Agents in it who are behind the final numbers.
    pub size: u32,
    /// Final view.
    pub bands: Bands,
    /// Change in support. Null without a discussion, or when no one in the segment gave a
    /// clear answer at the start or at the end.
    pub support_change: Option<f64>,
    /// Whether that is more than answers that vary, see [`Support::change_beyond_noise`].
    pub support_change_beyond_noise: Option<bool>,
    /// How many people of the segment are behind `bands`.
    pub responses: Responses,
    /// Final mean sentiment. Null when no one gave a clear answer.
    pub sentiment: Option<f64>,
    /// How many people of the segment are behind `sentiment`.
    pub sentiment_responses: Responses,
    /// Most chosen option of the first `choice` outcome. Null for a tie, and without a final
    /// poll or a clear answer. Who is behind it is in `segments` of that outcome.
    pub top_decision: Option<TopDecision>,
    /// Fewer than 10 people: show counts, not percentages.
    pub counts_only: bool,
}

/// An agent others engaged with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    /// Agent id.
    pub agent_id: String,
    /// Name.
    pub name: String,
    /// Occupation.
    pub occupation: String,
    /// Segment, if any.
    pub segment_id: Option<String>,
    /// `2 x replies + agrees + 0.5 x disagrees`.
    pub score: f64,
    /// `score` as a part of the scores of everyone, 0 to 1.
    pub share: f64,
    /// Replies received from others.
    pub replies: u32,
    /// Agreements received.
    pub agrees: u32,
    /// Disagreements received.
    pub disagrees: u32,
    /// Final stance. Null when they never took a clear one.
    pub stance: Option<f64>,
}

/// Whether those who spoke were like everyone else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGap {
    /// Support among agents who posted or replied during the rounds.
    pub posters: Share,
    /// Support among all agents.
    pub everyone: Share,
    /// Difference. Positive when the conversation sounded more supportive than people were.
    pub gap: f64,
    /// Whether people without a clear position could change either side.
    pub in_doubt: bool,
}

/// Most engaged voices. Measures engagement, not persuasion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Voices {
    /// Up to eight, highest score first.
    pub top: Vec<Voice>,
    /// Null when no one who posted during the rounds took a clear position.
    pub gap: Option<VoiceGap>,
}

/// Why a post stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NotableReason {
    /// No post got more replies.
    MostReplies,
    /// No post got more agreement.
    MostAgreement,
    /// No post got more disagreement.
    MostDisagreement,
    /// The next highest score, counted as for [`Voice::score`], among the posts not listed
    /// for another reason.
    NextByScore,
}

/// A post that others responded to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NotablePost {
    /// Post id.
    pub post_id: String,
    /// Why it is here.
    pub reason: NotableReason,
    /// Who wrote it.
    pub agent_id: String,
    /// Their name.
    pub agent_name: String,
    /// Their occupation.
    pub occupation: String,
    /// Round it was written in. 0 for a first reaction, from before the discussion.
    pub round: u32,
    /// Text.
    pub text: String,
    /// The author's stance at the time. Null when they had not taken a clear one.
    pub stance: Option<f64>,
    /// Replies from others.
    pub replies: u32,
    /// Agreements from others.
    pub agrees: u32,
    /// Disagreements from others.
    pub disagrees: u32,
}

/// Activity in one round.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RoundActivity {
    /// Round number, from 1.
    pub round: u32,
    /// Agents who were online.
    pub active: u32,
    /// Online agents who posted, replied or reacted.
    pub participants: u32,
    /// `participants / active`. Null when no one was online.
    pub participation: Option<f64>,
    /// New posts.
    pub posts: u32,
    /// Replies.
    pub replies: u32,
    /// Agreements.
    pub agrees: u32,
    /// Disagreements.
    pub disagrees: u32,
}

/// How much people had to say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Engagement {
    /// Posts, including each agent's first reaction.
    pub posts: u32,
    /// Replies.
    pub replies: u32,
    /// Agreements and disagreements.
    pub reactions: u32,
    /// Participants among online agents over all rounds. Null without rounds.
    pub participation: Option<f64>,
    /// Per round.
    pub rounds: Vec<RoundActivity>,
}

/// What a warning is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum WarningKind {
    /// First answers were nearly the same.
    LowSpread,
    /// Nearly everyone picked one option.
    NearUnanimous,
    /// Many posts repeat each other.
    RepetitivePosts,
    /// Discussion moved views no more than asking twice did.
    WithinNoise,
    /// Agents are missing from the results.
    LowCoverage,
    /// Many steps failed.
    FailedCalls,
    /// People without a clear answer could change how one question reads.
    MissingAnswers,
    /// The same for how people feel, their emotion or their confidence.
    MissingMood,
    /// The run stopped early, or too few people answered the final poll.
    Incomplete,
    /// Parts of many answers stayed missing or unclear after asking twice.
    UnclearAnswers,
    /// The model sends the format example back instead of answering.
    CopiedExample,
    /// A step of the write-up is missing.
    MissingAnalysis,
    /// Some posts or answers could not be sorted, so the shares of themes or groups leave
    /// them out.
    UnsortedText,
}

/// A reason to be careful with the results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// Category.
    pub kind: WarningKind,
    /// Sentence for a person.
    pub message: String,
    /// The outcome it is about. Null for the statement and for the run as a whole.
    pub outcome_id: Option<String>,
    /// Whether the whole result should not be used: the model copied the example, or fewer
    /// than 80% of the people are behind it. Say it above the numbers. A comparison calls no
    /// difference clear when a side has such a warning.
    pub unusable: bool,
}

/// How much weight the run can bear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Reliability {
    /// Agents the user asked for.
    pub planned: u32,
    /// Agents behind the final numbers: those with at least one clear answer. See
    /// `responses` for a single question.
    pub answered: u32,
    /// `answered / planned`.
    pub coverage: f64,
    /// Steps that failed after every retry, among all steps tried. A step is one answer of
    /// one person, one batch of new people and so on, however many calls it took.
    pub failed_call_rate: f64,
    /// People whose answer failed in the poll that gives the result, among those asked: the
    /// final poll, or the first answers without a discussion. Null when that poll was not
    /// taken.
    pub failed_poll_rate: Option<f64>,
    /// Mean confidence in the final answers that state one, 0 to 1. Null when none does, and
    /// after a discussion without a final poll, because rounds do not ask for it.
    pub mean_confidence: Option<f64>,
    /// How many people are behind `mean_confidence`. Null when no poll gives the result.
    pub confidence_responses: Option<Responses>,
    /// Spread of the first answers (standard deviation of stance, 0 to 1). Null when no one
    /// took a clear position.
    pub baseline_spread: Option<f64>,
    /// Share of posts that nearly repeat an earlier one.
    pub repeated_posts: f64,
    /// Times an agent named a new stance without a reason and kept the old one.
    pub kept_stances: u32,
    /// Parts of answers (stance, mood, emotion, confidence or an outcome) that stayed
    /// missing or unclear after asking twice. They are left out of the numbers.
    pub unclear_answers: u32,
    /// Answers that only repeat the format example from the prompt.
    pub copied_examples: u32,
    /// Tokens, calls and time.
    pub usage: Usage,
    /// Things to be careful about, most important first.
    pub warnings: Vec<Warning>,
    /// Steps that failed, up to 20.
    pub issues: Vec<Issue>,
    /// What simulated people can and cannot tell you.
    pub caveat: String,
}

/// Every metric of a run, plus the written report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    /// Which simulation.
    pub simulation_id: String,
    /// Its status when the results were computed.
    pub status: SimulationStatus,
    /// Where the final numbers come from.
    pub final_source: FinalSource,
    /// Agents behind the final numbers: those with at least one clear answer.
    pub answered: u32,
    /// Support, neutral and oppose.
    pub support: Support,
    /// Opinion over the run.
    pub opinion: Vec<OpinionPoint>,
    /// One entry per outcome.
    pub decisions: Vec<Decision>,
    /// Mood.
    pub sentiment: Sentiment,
    /// Whether people agree with each other.
    pub consensus: Score,
    /// Whether there are two camps.
    pub polarization: Score,
    /// Whether discussion changed views. Null without a discussion, or when no one took a
    /// clear position both before and after it.
    pub minds_changed: Option<MindsChanged>,
    /// What people wrote about.
    pub themes: Themes,
    /// By segment. Empty without segments.
    pub segments: Vec<SegmentResult>,
    /// Whose posts drew engagement.
    pub voices: Voices,
    /// Up to five posts that drew the most responses, each once. Empty when no one
    /// responded to anyone.
    pub notable_posts: Vec<NotablePost>,
    /// Activity.
    pub engagement: Engagement,
    /// How much weight the run can bear.
    pub reliability: Reliability,
    /// Written report. Null until it is written, or when that step failed.
    pub report: Option<Report>,
}

/// Key numbers for lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    /// Whether the result should not be used at all, see [`Warning::unusable`]. Show it before
    /// the numbers. Null when that is not known, in runs from before this was stored.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub unusable: Option<bool>,
    /// Support share so far.
    pub support: Share,
    /// How many of the people asked are behind `support`. Null in runs from before this was
    /// stored.
    #[serde(default)]
    pub support_responses: Option<Responses>,
    /// Change since the first answers. Null without a discussion or without clear answers.
    pub support_change: Option<f64>,
    /// See [`Support::change_beyond_noise`]. Null also in runs from before this was stored.
    #[serde(default)]
    pub support_change_beyond_noise: Option<bool>,
    /// Mean sentiment. Null when no one gave a clear answer.
    pub sentiment: Option<f64>,
    /// How many people are behind `sentiment`. Null in runs from before this was stored.
    #[serde(default)]
    pub sentiment_responses: Option<Responses>,
    /// Sentiment in words. Null without a mean.
    pub sentiment_label: Option<String>,
    /// Most chosen option of the first `choice` outcome.
    pub top_decision: Option<TopDecision>,
    /// How many of the people asked are behind `top_decision`. Also there without one, when
    /// options tied for the most answers: that question got clear answers, but has no top.
    /// Null without a `choice` outcome or a poll that asked it, and in runs from before this
    /// was counted.
    #[serde(default)]
    pub top_decision_responses: Option<Responses>,
    /// The report's headline, once written.
    pub text: Option<String>,
}

impl Results {
    /// Whether a warning says that the whole result should not be used.
    pub fn unusable(&self) -> bool {
        let warnings = &self.reliability.warnings;
        warnings.iter().any(|warning| warning.unusable)
    }
}

impl Headline {
    /// Reads a stored headline. Counts from before `inDoubt` was stored are dropped: a guess
    /// would hide the doubt.
    pub(crate) fn stored(text: &str) -> Option<Self> {
        let mut stored: serde_json::Value = serde_json::from_str(text).ok()?;
        for key in ["supportResponses", "topDecisionResponses"] {
            if let Some(counts) = stored.get_mut(key)
                && counts.get("inDoubt").is_none()
            {
                counts.take();
            }
        }
        serde_json::from_value(stored).ok()
    }
}

/// A factor that differs between two simulations. When the notes differ, the values carry
/// them in parentheses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactorDifference {
    /// Factor name.
    pub name: String,
    /// Value in the first simulation. Null when it has no such factor.
    pub a: Option<String>,
    /// Value in the second simulation. Null when it has no such factor.
    pub b: Option<String>,
}

/// Difference between two shares, second minus first, with a 95% interval (Newcombe's
/// hybrid score interval).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShareDelta {
    /// Share in the first simulation.
    pub a: Share,
    /// Share in the second simulation.
    pub b: Share,
    /// `b - a`. Null when a side has no clear answers, like the interval.
    pub delta: Option<f64>,
    /// Lower end of the interval.
    pub low: Option<f64>,
    /// Upper end of the interval.
    pub high: Option<f64>,
    /// Whether the interval leaves out zero. Never true when `inDoubt` is on either side or
    /// a side is unusable. It covers chance among the people of the two runs. Whole runs
    /// vary too.
    pub clear: bool,
}

/// Why a difference cannot be taken as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ComparisonCaveat {
    /// People without a clear answer could change a side, see [`Responses::in_doubt`]. No
    /// difference is called clear then.
    MissingAnswers,
    /// A side is not the result of a completed run.
    PartialRun,
}

/// One option in both simulations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OptionDelta {
    /// Option text.
    pub option: String,
    /// Difference.
    pub change: ShareDelta,
}

/// A `choice` both simulations asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DecisionDelta {
    /// The question.
    pub prompt: String,
    /// Options both have.
    pub options: Vec<OptionDelta>,
    /// How many of the people asked are behind each side.
    pub responses: ResponsesPair,
    /// Why these differences need care. Null when nothing speaks against them.
    /// `missingAnswers` goes before `partialRun`.
    pub caveat: Option<ComparisonCaveat>,
}

/// A `scale` both simulations asked with the same ends: `b - a` of the means, with a 95%
/// interval.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScaleDelta {
    /// The question.
    pub prompt: String,
    /// Lowest possible value.
    pub min: f64,
    /// Highest possible value.
    pub max: f64,
    /// Decimals of every number here except the interval, which has one more.
    pub decimals: u32,
    /// Mean in the first simulation. Null when no one gave a clear answer.
    pub a: Option<f64>,
    /// Mean in the second simulation.
    pub b: Option<f64>,
    /// `b - a`, rounded once. Null when a side has no mean, like the interval.
    pub delta: Option<f64>,
    /// Lower end of the interval.
    pub low: Option<f64>,
    /// Upper end of the interval.
    pub high: Option<f64>,
    /// See [`ShareDelta::clear`].
    pub clear: bool,
    /// How many of the people asked are behind each side.
    pub responses: ResponsesPair,
    /// Why this difference needs care, as in [`DecisionDelta::caveat`].
    pub caveat: Option<ComparisonCaveat>,
}

/// Why a question is not compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NotComparedReason {
    /// Answers in free text have no difference to calculate.
    Open,
    /// Only the first simulation asks it.
    OnlyInFirst,
    /// Only the second simulation asks it.
    OnlyInSecond,
    /// One asks it as a choice, the other as a scale or in free text.
    DifferentKind,
    /// The scales have different ends.
    DifferentScale,
    /// Some options are in one simulation only. The others are compared.
    DifferentOptions,
    /// A side has no final poll that asked it.
    NoFinalPoll,
}

/// A question, or a part of it, that a comparison leaves out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NotCompared {
    /// The question.
    pub prompt: String,
    /// Why.
    pub reason: NotComparedReason,
    /// The same as a sentence for a person.
    pub message: String,
}

/// Something that holds for either side of a comparison.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SidePair {
    /// The first simulation.
    pub a: bool,
    /// The second simulation.
    pub b: bool,
}

/// Random seeds of two simulations. Null when one was not started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SeedPair {
    /// Seed of the first simulation.
    pub a: Option<u32>,
    /// Seed of the second simulation.
    pub b: Option<u32>,
}

/// Two simulations side by side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    /// First simulation id.
    pub a: String,
    /// Second simulation id.
    pub b: String,
    /// Factors that differ.
    pub factors: Vec<FactorDifference>,
    /// Other parts of the setup that differ, for example `Model`. When this is not
    /// empty, the difference cannot be put down to the factors alone.
    pub other_differences: Vec<String>,
    /// Seeds. A duplicate keeps the seed of its original, simulations made one by one have
    /// different ones. Neither is a difference in setup.
    pub seeds: SeedPair,
    /// Difference in support.
    pub support: ShareDelta,
    /// How many of the people asked are behind each side of `support`.
    pub support_responses: ResponsesPair,
    /// Why the difference in support needs care. Null when nothing speaks against it.
    /// `missingAnswers` goes before `partialRun`. Every decision has its own.
    pub caveat: Option<ComparisonCaveat>,
    /// Difference in each shared `choice` that both final polls answered.
    pub decisions: Vec<DecisionDelta>,
    /// Difference in each shared `scale` that both final polls asked.
    pub scales: Vec<ScaleDelta>,
    /// What is not in `decisions` or `scales`, and why.
    pub not_compared: Vec<NotCompared>,
    /// Which sides have a warning that makes their result unusable, see
    /// [`Warning::unusable`]. No difference is called clear then.
    pub unusable: SidePair,
    /// How many differences have an interval: support, every option and every scale.
    pub differences: u32,
    /// What `clear` leaves open: that whole runs vary too, and that some of many
    /// differences look clear by chance. Null when nothing is clear. `note` ends with it.
    pub chance_note: Option<String>,
    /// One sentence on how to read it.
    pub note: String,
}
