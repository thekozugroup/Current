//! Telling a key from a name, so that one typed into the wrong field is caught.

use std::ops::RangeInclusive;

/// How sure it is that a text has a key in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Look {
    /// Nothing but 32 hexadecimal digits or a UUID. Accounts and resources have such ids,
    /// and a few services have such keys.
    Id,
    /// A long mix of letters and digits. Ids can look like that too.
    Likely,
    /// Starts like the keys of a known service, and goes on like one.
    Known,
}

/// The characters that follow the start of a key.
#[derive(Debug, Clone, Copy)]
enum Alphabet {
    /// Letters, and hardly a digit.
    Letters,
    /// Letters and digits.
    Plain,
    /// Letters, digits, `_` and `-`.
    Url,
    /// Capitals and digits.
    Capitals,
    /// Small letters and digits.
    Small,
    /// Hexadecimal digits.
    Hex,
}

/// Kinds of keys with a fixed form: how they start, what follows, and how long that is.
const SHAPES: [(&str, Alphabet, RangeInclusive<usize>); 35] = [
    // OpenAI, Moonshot, DeepSeek, DashScope and LiteLLM.
    ("sk-", Alphabet::Plain, 48..=48),
    ("sk-", Alphabet::Hex, 32..=32),
    ("sk-", Alphabet::Url, 22..=22),
    ("sk-proj-", Alphabet::Url, 40..=250),
    ("sk-svcacct-", Alphabet::Url, 40..=250),
    ("sk-admin-", Alphabet::Url, 40..=250),
    ("sk-ant-", Alphabet::Url, 80..=250),
    ("sk-or-v1-", Alphabet::Hex, 64..=64),
    ("gsk_", Alphabet::Plain, 52..=52),
    ("csk-", Alphabet::Small, 48..=48),
    ("hf_", Alphabet::Letters, 34..=34),
    ("api_org_", Alphabet::Letters, 34..=34),
    ("r8_", Alphabet::Plain, 37..=37),
    ("AIza", Alphabet::Url, 35..=35),
    ("AQ.Ab8", Alphabet::Url, 40..=60),
    ("ya29.", Alphabet::Url, 40..=2000),
    ("xai-", Alphabet::Plain, 80..=80),
    ("pplx-", Alphabet::Plain, 48..=48),
    ("fw_", Alphabet::Plain, 22..=24),
    ("tgp_v1_", Alphabet::Url, 43..=43),
    ("nvapi-", Alphabet::Url, 64..=64),
    ("ghp_", Alphabet::Plain, 36..=36),
    ("gho_", Alphabet::Plain, 36..=36),
    ("ghu_", Alphabet::Plain, 36..=36),
    ("ghs_", Alphabet::Plain, 36..=36),
    ("ghr_", Alphabet::Plain, 36..=36),
    ("glpat-", Alphabet::Url, 20..=20),
    ("glpat-", Alphabet::Url, 27..=27),
    // AWS, always 20 characters. Some have hardly a digit.
    ("AKIA", Alphabet::Capitals, 16..=16),
    ("ASIA", Alphabet::Capitals, 16..=16),
    ("ABSK", Alphabet::Plain, 100..=250),
    ("pa-", Alphabet::Url, 43..=43),
    ("jina_", Alphabet::Plain, 60..=60),
    ("dapi", Alphabet::Hex, 32..=32),
    ("sk_live_", Alphabet::Plain, 24..=24),
];

/// How keys of well-known services start. After these, a tail of another length counts
/// too when it is mixed like a key.
const PREFIXES: [&str; 20] = [
    "sk-",
    "sk_",
    "gsk_",
    "csk-",
    "hf_",
    "r8_",
    "AIza",
    "xai-",
    "pk_",
    "rk_",
    "ghp_",
    "gho_",
    "github_pat_",
    "glpat-",
    "nvapi-",
    "pplx-",
    "fw_",
    "tgp_",
    "eyJ",
    "ya29.",
];

/// Whether a text starts like the keys of a well-known service, whatever follows. Stricter
/// than [`find`], for places where a key would be a mistake and a name has another form.
pub fn starts_like_a_key(text: &str) -> bool {
    PREFIXES.iter().any(|prefix| text.starts_with(prefix))
}

/// The surest look of any word in a text. Addresses and pairs such as `Bearer <key>` are
/// taken apart first.
pub(crate) fn find(text: &str) -> Option<Look> {
    let inside = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+');
    let mut before = "";
    let mut surest = None;
    for part in text.split_inclusive(|c| !inside(c)) {
        let word = part.trim_end_matches(|c| !inside(c));
        // The commit of a model, as in `owner/model@<commit>`.
        let revision = before.ends_with('@') && before.len() > 1 && is_commit(word);
        if !revision {
            surest = surest.max(look(word));
        }
        before = part;
    }
    surest
}

/// Like [`find`], for an address. A host name can have random labels and is no secret, so
/// only the form of a known key counts there. Nor is the id of an account or a resource in
/// the path, where the address of a service is known to have one.
pub(crate) fn find_in_url(url: &str) -> Option<Look> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (user, host) = authority.rsplit_once('@').unwrap_or(("", authority));
    let host_look = (host.split(['.', ':']))
        .filter_map(look)
        .filter(|look| *look == Look::Known)
        .max();
    let (path, rest) = path.split_at(path.find(['?', '#']).unwrap_or(path.len()));
    let mut before = String::new();
    let mut surest = host_look.max(find(user)).max(find(rest));
    for segment in path.split('/').skip(1) {
        let look = find(segment);
        let expected = is_uuid(segment) || holds_account(host, &before);
        if !(look == Some(Look::Id) && expected) {
            surest = surest.max(look);
        }
        before.push('/');
        before.push_str(segment);
    }
    surest
}

/// Whether the next part of a path at this host is the id of an account. Cloudflare's
/// addresses have one in the middle.
fn holds_account(host: &str, before: &str) -> bool {
    let name = host.split(':').next().unwrap_or_default();
    [
        ("gateway.ai.cloudflare.com", "/v1"),
        ("api.cloudflare.com", "/client/v4/accounts"),
    ]
    .iter()
    .any(|(at, path)| name.eq_ignore_ascii_case(at) && before == *path)
}

/// A UUID as it is usually written, in groups of 8, 4, 4, 4 and 12 digits.
fn is_uuid(text: &str) -> bool {
    text.split('-').map(str::len).eq([8, 4, 4, 4, 12])
        && text.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

fn look(word: &str) -> Option<Look> {
    // The last character of a key can be a `-`.
    let open = word.trim_start_matches(['-', '.', '+']);
    let word = open.trim_end_matches(['-', '.', '+']);
    let known = SHAPES.iter().any(|(prefix, alphabet, length)| {
        [open, word]
            .iter()
            .filter_map(|word| word.strip_prefix(prefix))
            // What follows a full stop is another part, as in a JSON web token.
            .filter_map(|rest| rest.split('.').next())
            .any(|rest| length.contains(&rest.len()) && is_random(rest, *alphabet))
    }) || PREFIXES
        .iter()
        .filter_map(|prefix| word.strip_prefix(prefix))
        .any(|rest| mixed(rest, 12) || hexadecimal(rest));
    if known {
        return Some(Look::Known);
    }
    if is_uuid(word) || (word.len() == 32 && word.chars().all(|c| c.is_ascii_hexdigit())) {
        return Some(Look::Id);
    }
    let likely = word.split('.').any(hexadecimal) || (word.len() >= 24 && mixed(word, 16)) || {
        let part = longest_part(word);
        part.len() >= 28 && part.contains(|c: char| c.is_ascii_digit()) && is_mixed_case(part, 3)
    };
    likely.then_some(Look::Likely)
}

/// Whether a text of the right length for a key uses only its characters, and reads like
/// chance rather than like words.
fn is_random(text: &str, alphabet: Alphabet) -> bool {
    let all = |allowed: fn(char) -> bool| text.chars().all(allowed);
    match alphabet {
        Alphabet::Hex => all(|c| c.is_ascii_hexdigit()),
        Alphabet::Capitals => all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
        Alphabet::Small => {
            all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && words(text).count() * 5 >= text.len()
        }
        Alphabet::Letters => all(|c| c.is_ascii_alphanumeric()) && is_mixed_case(text, 5),
        Alphabet::Plain => all(|c| c.is_ascii_alphanumeric()) && is_mixed_case(text, 4),
        Alphabet::Url => {
            // A short tail can also be a name, such as `Llama-3-8B-Instruct-V2`.
            let breaks = text.matches(['-', '_']).count();
            let longest = words(text).max().unwrap_or_default();
            let named = (breaks >= 3 && longest >= 6) || (breaks >= 2 && longest >= 8);
            all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                && is_mixed_case(text, 4)
                && (text.len() >= 32 || !named)
        }
    }
}

/// Whether a text has capitals and small letters, in at least five words of at most so
/// many characters on average.
fn is_mixed_case(text: &str, most: usize) -> bool {
    let letters = text.chars().filter(char::is_ascii_alphanumeric).count();
    let count = words(text).count();
    text.contains(|c: char| c.is_ascii_uppercase())
        && text.contains(|c: char| c.is_ascii_lowercase())
        && count >= 5
        && count * most >= letters
}

/// The lengths of the words and numbers in a text. A capital starts a word when a small
/// letter follows, so `myAPIKey2` has four.
fn words(text: &str) -> impl Iterator<Item = usize> {
    let bytes = text.as_bytes();
    let kind = |c: &u8| (c.is_ascii_digit(), c.is_ascii_uppercase());
    (bytes.split(|c| !c.is_ascii_alphanumeric()))
        .filter(|part| !part.is_empty())
        .flat_map(move |part| {
            let starts = (0..part.len()).filter(move |&at| {
                let capital = |at: usize| part.get(at).is_some_and(u8::is_ascii_uppercase);
                let small = |at: usize| part.get(at).is_some_and(u8::is_ascii_lowercase);
                at == 0
                    || (capital(at) && small(at + 1))
                    || (kind(&part[at]) != kind(&part[at - 1]) && !(capital(at - 1) && small(at)))
            });
            let ends = starts.clone().skip(1).chain([part.len()]);
            starts.zip(ends).map(|(start, end)| end - start)
        })
}

/// A commit of a Git repository: 40 hexadecimal digits.
fn is_commit(word: &str) -> bool {
    word.len() == 40 && word.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

fn longest_part(text: &str) -> &str {
    text.split(['_', '-', '.', '+'])
        .max_by_key(|part| part.len())
        .unwrap_or_default()
}

fn hexadecimal(text: &str) -> bool {
    let digits = text.chars().filter(|c| *c != '-');
    digits.clone().count() >= 32 && digits.clone().all(|c| c.is_ascii_hexdigit())
}

/// Whether the longest part has at least so many characters and changes between capitals,
/// small letters and digits all the time. Names are words with a few numbers.
fn mixed(text: &str, least: usize) -> bool {
    let letters = longest_part(text).as_bytes();
    let class = |c: u8| (c.is_ascii_digit(), c.is_ascii_uppercase());
    let changes = letters
        .windows(2)
        .filter(|pair| class(pair[0]) != class(pair[1]))
        .count();
    let numbers = letters
        .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
        .filter(|run| run[0].is_ascii_digit())
        .count();
    letters.len() >= least
        && (numbers >= 5
            || (numbers >= 2 && changes * 3 >= letters.len())
            || changes * 2 >= letters.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Rng;

    /// Ends of keys, put together here so that no scanner takes this file for a leak.
    const TAIL: &str = "4fJ29dkF7jQ0x8LmP3vR6tYw";
    const LETTERS: &str = "qRtYbNmKjHgFdSaZxCvBwErT";

    #[test]
    fn keys_are_told_from_names() {
        for prefix in PREFIXES {
            for tail in [TAIL, LETTERS] {
                let key = format!("{prefix}{tail}");
                assert_eq!(find(&key), Some(Look::Known), "{key}");
            }
        }
        let known = [
            format!("sk-proj-{TAIL}"),
            format!("sk-ant-api03-{TAIL}-{LETTERS}"),
            format!("sk_live_{TAIL}"),
            format!("sk-{}", "0123456789abcdef".repeat(2)),
            format!("tgp_v1_{TAIL}"),
            format!("AKIA{}", "IOSFODNN7EXAMPLE"),
            format!("AKIA{}", "ABCDEFGHIJKLMNOP"),
            format!("Authorization: Bearer sk-{TAIL}"),
            format!("https://hf_{TAIL}@x.test/v1"),
            format!("https://x.test/gsk_{TAIL}/v1?a=b"),
        ];
        for key in &known {
            assert_eq!(find(key), Some(Look::Known), "{key}");
        }
        for key in [
            "0123456789abcdef0123456789abcdef",
            "deadbeefDEADBEEFdeadbeefDEADBEEF",
            "f47ac10b-58cc-4372-a567-0e02b2c3d479",
        ] {
            assert_eq!(find(key), Some(Look::Id), "{key}");
        }
        for key in [
            "Zx81kQ02mVb7LpR4tYw9Nc3J",
            "a8f3k2m9x4q7z1w6e5r0t8y3",
            "K7QX2M9PL4VN8RT3WY6ZB1CD",
            "AbCdEfGhIjKlMnOpQrStUvWx",
        ] {
            assert_eq!(find(key), Some(Look::Likely), "{key}");
        }
        // One digit more, or a word before it, is no form of an id.
        let digits = HEX.repeat(2);
        for key in [format!("{digits}0"), format!("x.{digits}")] {
            assert_eq!(find(&key), Some(Look::Likely), "{key}");
        }
        for name in [
            // Variables.
            "OPENAI_API_KEY",
            "OPENAI_API_KEY_2",
            "AWS_BEDROCK_EU_WEST_1_LONG_LIVED_KEY_2",
            "MY_COMPANY_INTERNAL_GATEWAY_TOKEN_FOR_MODELS",
            "MyCompanyOpenAiProductionKey",
            "GPT4O5TURBO16KKEY4PRODUCTION",
            "my_long_lowercase_variable_name",
            "hf_token",
            "hf_token_for_production2024",
            "HF_TOKEN",
            "xai_api_key",
            "skynet_key",
            "SKYNET_KEY",
            "sk_internationalization_key",
            "AKIA_KEY",
            "AKIA_PRODUCTION_2",
            "AKIAKEYS",
            "fw_api_key",
            "pk_live_key",
            "r8_token",
            "key",
            "",
            // Headers.
            "X-Api-Key",
            "Ocp-Apim-Subscription-Key",
            "Helicone-Cache-Bucket-Max-Size",
            "xai-api-version",
            // Endpoints and models.
            "My endpoint (work) 2",
            "meta-llama/Llama-3.3-70B-Instruct-Turbo",
            "accounts/fireworks/models/llama-v3p1-405b-instruct",
            "claude-sonnet-4-20250514",
            "gpt-4o-mini-2024-07-18",
            "hf.co/bartowski/DeepSeek-R1-Distill-Qwen-32B-GGUF:Q4_K_M",
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "https://my-resource.openai.azure.com/openai/deployments/gpt4o",
        ] {
            assert_eq!(find(name), None, "{name}");
        }
    }

    const LETTERS_ONLY: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    const ALPHANUMERIC: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    const URL_SAFE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
    const LOWER: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
    const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    const HEX: &str = "0123456789abcdef";

    /// How many random keys of each format are tried.
    const DRAWS: usize = 4_000;

    fn random(rng: &mut Rng, alphabet: &str, length: usize) -> String {
        (0..length)
            .map(|_| char::from(rng.pick(alphabet.as_bytes()).unwrap()))
            .collect()
    }

    /// Of [`DRAWS`] random keys, how many percent do not get the look.
    fn missed(rng: &mut Rng, format: (&str, &str, usize, &str), look: Look) -> f64 {
        let (prefix, alphabet, length, end) = format;
        let missed = (0..DRAWS)
            .filter(|_| {
                let key = format!("{prefix}{}{end}", random(rng, alphabet, length));
                find(&key) < Some(look)
            })
            .count();
        missed as f64 * 100.0 / DRAWS as f64
    }

    /// The keys are made at run time from a fixed seed, so none is in this file.
    #[test]
    fn keys_of_known_services_are_recognised() {
        let formats = [
            ("OpenAI", ("sk-", ALPHANUMERIC, 48, "")),
            ("OpenAI project", ("sk-proj-", URL_SAFE, 156, "")),
            ("OpenAI service account", ("sk-svcacct-", URL_SAFE, 156, "")),
            ("OpenAI admin", ("sk-admin-", URL_SAFE, 120, "")),
            ("Anthropic", ("sk-ant-api03-", URL_SAFE, 93, "AA")),
            ("Anthropic OAuth", ("sk-ant-oat01-", URL_SAFE, 93, "AA")),
            ("Anthropic admin", ("sk-ant-admin01-", URL_SAFE, 93, "AA")),
            ("OpenRouter", ("sk-or-v1-", HEX, 64, "")),
            ("DeepSeek and DashScope", ("sk-", HEX, 32, "")),
            ("LiteLLM", ("sk-", URL_SAFE, 22, "")),
            ("Groq", ("gsk_", ALPHANUMERIC, 52, "")),
            ("Cerebras", ("csk-", LOWER, 48, "")),
            ("Hugging Face", ("hf_", LETTERS_ONLY, 34, "")),
            (
                "Hugging Face organization",
                ("api_org_", LETTERS_ONLY, 34, ""),
            ),
            ("Replicate", ("r8_", ALPHANUMERIC, 37, "")),
            ("Google", ("AIzaSy", URL_SAFE, 33, "")),
            ("Google, newer", ("AQ.Ab8", URL_SAFE, 45, "")),
            ("Google Vertex AI", ("ya29.", URL_SAFE, 120, "")),
            ("xAI", ("xai-", ALPHANUMERIC, 80, "")),
            ("Perplexity", ("pplx-", ALPHANUMERIC, 48, "")),
            ("Fireworks, 22", ("fw_", ALPHANUMERIC, 22, "")),
            ("Fireworks, 24", ("fw_", ALPHANUMERIC, 24, "")),
            ("Together", ("tgp_v1_", URL_SAFE, 43, "")),
            ("NVIDIA", ("nvapi-", URL_SAFE, 64, "")),
            ("GitHub", ("ghp_", ALPHANUMERIC, 36, "")),
            ("GitHub OAuth", ("gho_", ALPHANUMERIC, 36, "")),
            ("GitHub user", ("ghu_", ALPHANUMERIC, 36, "")),
            ("GitHub server", ("ghs_", ALPHANUMERIC, 36, "")),
            ("GitHub fine-grained", ("github_pat_", ALPHANUMERIC, 82, "")),
            ("GitLab", ("glpat-", URL_SAFE, 20, "")),
            ("AWS", ("AKIA", UPPER, 16, "")),
            ("AWS temporary", ("ASIA", UPPER, 16, "")),
            ("AWS Bedrock", ("ABSK", ALPHANUMERIC, 128, "")),
            ("Voyage", ("pa-", URL_SAFE, 43, "")),
            ("Jina", ("jina_", ALPHANUMERIC, 60, "")),
            ("Databricks", ("dapi", HEX, 32, "")),
            ("Stripe", ("sk_live_", ALPHANUMERIC, 24, "")),
            ("JSON web token", ("eyJhbGciOi", URL_SAFE, 120, "")),
        ];
        // Nothing says whose they are, so they can also be ids.
        let unnamed = [
            ("Azure, newer", ("", ALPHANUMERIC, 84, "")),
            ("Together, older", ("", HEX, 64, "")),
            ("Mistral, AI21 and DeepInfra", ("", ALPHANUMERIC, 32, "")),
            ("Cohere", ("", ALPHANUMERIC, 40, "")),
            ("Zhipu", ("", HEX, 32, ".abcdEFGH1234abcd")),
            ("Nebius", ("v1.", URL_SAFE, 120, "")),
        ];
        // These have the form of an account's id.
        let ids = [("Azure and SambaNova", ("", HEX, 32, ""))];
        let mut rng = Rng::new(11, &[4]);
        let mut bad = Vec::new();
        for (formats, look) in [
            (&formats[..], Look::Known),
            (&unnamed[..], Look::Likely),
            (&ids[..], Look::Id),
        ] {
            for (name, format) in formats {
                let rate = missed(&mut rng, *format, look);
                println!("{name} | {rate:.2} %");
                if rate >= 0.5 {
                    bad.push((name, rate));
                }
            }
        }
        assert!(bad.is_empty(), "missed too often: {bad:?}");
    }

    #[test]
    fn ordinary_names_are_no_keys() {
        let names = "
            OPENAI_API_KEY ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN AZURE_OPENAI_API_KEY
            AZURE_OPENAI_API_KEY_EASTUS2 GEMINI_API_KEY GOOGLE_GENERATIVE_AI_API_KEY HF_TOKEN
            HUGGINGFACE_HUB_TOKEN HUGGINGFACEHUB_API_TOKEN HUGGING_FACE_HUB_TOKEN GROQ_API_KEY
            MISTRAL_API_KEY DEEPSEEK_API_KEY TOGETHERAI_API_KEY OPENROUTER_API_KEY
            FIREWORKS_API_KEY REPLICATE_API_TOKEN PERPLEXITYAI_API_KEY XAI_API_KEY
            CEREBRAS_API_KEY NVIDIA_NIM_API_KEY AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY
            AWS_BEARER_TOKEN_BEDROCK DASHSCOPE_API_KEY ZHIPUAI_API_KEY GITHUB_TOKEN
            GITLAB_TOKEN DATABRICKS_TOKEN SAMBANOVA_API_KEY LITELLM_MASTER_KEY
            K8S_SECRET_OPENAI_2 GPT4O5TURBO16KKEY4PRODUCTION AKIA_KEY ASIA_PACIFIC_KEY
            ASIAPACIFICGATEWAY2024
            openaiApiKey OpenAIKeyProd2024 MyCompanyOpenAiProductionKey2024
            hf_token hf_token_for_production2024 hf_token_llama3_8b_v2 hf_bge-small-en-v1.5
            hf_TokenForProductionEnvironmentTwo hf_TokenForTheProductionEnvironmentTwo
            glpat_token_name glpat-token-name glpat-my-token-for-2024
            sk_openai_prod_us_east_1_2025 sk-learn-7b-instruct-v2 sk-Llama-3-8B-Instruct-V2
            sk-Qwen3-30B-A3B-Instruct sk-MyCompanyGatewayProd01 fw_api_key fw_key_2
            fw_MyCompanyGatewayProd2024 tgp_v1_production_key_for_the_summer_campaign_2024
            nvapi-key-for-production xai_api_key pk_test_key_2024_v2 pa-production-key
            jina_embeddings_v3 dapi_token eyJ_KEY AIzaKeyForProduction r8_token gsk_token
            X-Api-Key x-goog-api-key Ocp-Apim-Subscription-Key cf-aig-authorization
            X-Portkey-Api-Key OpenAI-Beta X-Amz-Security-Token Helicone-Cache-Bucket-Max-Size
            gpt-4o-mini-2024-07-18 claude-opus-4-5-20251101 gemini-2.5-flash-preview-05-20
            meta-llama/Meta-Llama-3.1-405B-Instruct-FP8 mistralai/Mixtral-8x7B-Instruct-v0.1
            Qwen/Qwen2.5-Coder-32B-Instruct-AWQ unsloth/Qwen3-30B-A3B-GGUF:UD-Q4_K_XL
            us.anthropic.claude-3-5-sonnet-20241022-v2:0 deepseek-r1:14b-qwen-distill-q4_K_M
            @cf/meta/llama-3.3-70b-instruct-fp8-fast ft:gpt-4o-mini-2024-07-18:acme::9Xk2LmQp
                        llama-3.3-70b-0a1b2c3d4e5f my-model-rev-a3f9c2e1b7d8 qwen@sha-0a1b2c3d4e5f6071
            Work-laptop Production-EU-west-2 Llama-on-the-office-server vLLM-A100-node-07
            ";
        let names: Vec<&str> = names.split_whitespace().collect();
        assert!(names.len() >= 60);
        let taken: Vec<_> = names.iter().filter(|name| find(name).is_some()).collect();
        assert!(taken.is_empty(), "taken for keys: {taken:?}");
        // A readable name with the exact length of a GitLab token. It is put together here so
        // that a scanner reading this file does not take it for a token.
        let team = format!("glpat-{}", "MyTeam-Production-V2");
        assert_eq!(find(&team), None);
        // The same digits on their own can be the key of a service.
        let commit = "0a1b2c3d4e5f60718293".repeat(2);
        let model = format!("meta-llama/Llama-3.3-70B-Instruct@{commit}");
        assert_eq!(find(&model), None);
        assert_eq!(find(&commit), Some(Look::Likely));
        assert_eq!(find(&format!("@{commit}")), Some(Look::Likely));
    }

    #[test]
    fn a_host_name_is_no_key() {
        for url in [
            "https://x7k2m9qp4rt8vw3z.us-east-1.aws.endpoints.huggingface.cloud/v1",
            "https://a1b2c3d4e5.execute-api.us-east-1.amazonaws.com/prod",
            "https://x7k2m9qp4rt8vw3zx7k2m9qp4rt8vw3z.example.test:8443/v1",
            "https://0123456789abcdef0123456789abcdef.example.test",
            "http://f47ac10b-58cc-4372-a567-0e02b2c3d479.local/v1",
            "https://api.runpod.ai/v2/k3j2h4g5f6d7s8/openai/v1",
            "https://my-res.openai.azure.com/openai/deployments/gpt-4o-2024-08-06",
        ] {
            assert_eq!(find_in_url(url), None, "{url}");
        }
        let id = TAIL;
        for url in [
            format!("https://{id}@x.test/v1"),
            format!("https://me:{id}@x.test/v1"),
            format!("https://x.test/{id}/v1"),
            format!("https://x.test?key={id}"),
            format!("https://x.test/v1#{id}"),
        ] {
            assert_eq!(find_in_url(&url), Some(Look::Likely), "{url}");
        }
        for url in [
            format!("https://sk-{id}.x.test/v1"),
            format!("sk-{id}:443/v1"),
            format!("https://x.test/sk-{id}"),
            format!("https://sk-{id}@x.test"),
        ] {
            assert_eq!(find_in_url(&url), Some(Look::Known), "{url}");
        }
    }

    /// The addresses of some services have the id of an account or a resource in them.
    #[test]
    fn the_id_of_an_account_in_an_address_is_no_key() {
        let mut rng = Rng::new(13, &[1]);
        let id = random(&mut rng, HEX, 32);
        let uuid = "f47ac10b-58cc-4372-a567-0e02b2c3d479";
        for url in [
            format!("https://gateway.ai.cloudflare.com/v1/{id}/my-gw/openai"),
            format!("https://Gateway.AI.Cloudflare.com:443/v1/{id}"),
            format!("https://api.cloudflare.com/client/v4/accounts/{id}/ai/v1"),
            format!("https://{id}.openai.azure.com/openai/v1"),
            format!("https://{id}.cognitiveservices.azure.com/openai/deployments/gpt-4o"),
            format!("https://{id}.services.ai.azure.com/models"),
            format!("https://x.test/projects/{uuid}/v1"),
            format!("https://x.test/{}", uuid.to_uppercase()),
        ] {
            assert_eq!(find_in_url(&url), None, "{url}");
        }
        // Elsewhere it may be one, and nobody can tell.
        for url in [
            format!("https://x.test/{id}/v1"),
            format!("https://gateway.ai.cloudflare.com/{id}/v1"),
            format!("https://gateway.ai.cloudflare.com/v1/my-gw/{id}"),
            format!("https://api.cloudflare.com/v1/{id}"),
            format!("https://api.cloudflare.com.x.test/client/v4/accounts/{id}"),
            format!("https://x.test/v1?id={uuid}"),
            format!("https://{uuid}@x.test/v1"),
        ] {
            assert_eq!(find_in_url(&url), Some(Look::Id), "{url}");
        }
        // A known key, or another long mix, is what it is in these places too.
        let mixed = random(&mut rng, ALPHANUMERIC, 40);
        for (key, look) in [
            (format!("sk-{id}"), Look::Known),
            (format!("dapi{id}"), Look::Known),
            (mixed, Look::Likely),
            (id.repeat(2), Look::Likely),
        ] {
            for url in [
                format!("https://gateway.ai.cloudflare.com/v1/{key}/my-gw"),
                format!("https://api.cloudflare.com/client/v4/accounts/{key}/ai"),
            ] {
                assert_eq!(find_in_url(&url), Some(look), "{url}");
            }
        }
    }

    /// The id of an AWS key is always 20 characters long.
    #[test]
    fn longer_and_shorter_words_are_no_aws_keys() {
        let mut rng = Rng::new(12, &[1]);
        for prefix in ["AKIA", "ASIA"] {
            let key = |length: usize| {
                format!(
                    "{prefix}{}",
                    "PRODUCTIONKEYFOREUROPE".get(..length).unwrap()
                )
            };
            assert_eq!(find(&key(16)), Some(Look::Known));
            for length in [12, 15, 17, 18, 22] {
                assert_eq!(find(&key(length)), None, "{length}");
            }
            let longer = format!("{prefix}{}", random(&mut rng, UPPER, 17));
            assert_ne!(find(&longer), Some(Look::Known));
        }
    }
}
