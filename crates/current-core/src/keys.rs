//! Telling a key from a name, so that one typed into the wrong field is caught.

/// How sure it is that a text has a key in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Look {
    /// A long mix of letters and digits. Ids can look like that too.
    Likely,
    /// Starts like the keys of a known service, and goes on like one.
    Known,
}

/// How the keys of well-known services start.
const PREFIXES: [&str; 21] = [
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
    "AKIA",
    "eyJ",
    "ya29.",
];

/// The surest look of any word in a text. Addresses and pairs such as `Bearer <key>` are
/// taken apart first.
pub(crate) fn find(text: &str) -> Option<Look> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '.' | '+'))
        .filter_map(look)
        .max()
}

fn look(word: &str) -> Option<Look> {
    let word = word.trim_matches(['-', '.', '+']);
    let known = PREFIXES
        .iter()
        .filter_map(|prefix| Some((*prefix, word.strip_prefix(prefix)?)))
        .any(|(prefix, rest)| match prefix {
            // Always 20 characters, and some have hardly a digit.
            "AKIA" => {
                rest.len() == 16
                    && rest
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            }
            _ => mixed(rest, 12) || hexadecimal(rest),
        });
    if known {
        return Some(Look::Known);
    }
    let likely = hexadecimal(word) || (word.len() >= 24 && mixed(word, 16));
    likely.then_some(Look::Likely)
}

fn hexadecimal(text: &str) -> bool {
    let digits = text.chars().filter(|c| *c != '-');
    digits.clone().count() >= 32 && digits.clone().all(|c| c.is_ascii_hexdigit())
}

/// Whether the longest part has at least so many characters and changes between capitals,
/// small letters and digits all the time. Names are words with a few numbers.
fn mixed(text: &str, least: usize) -> bool {
    let part = text
        .split(['_', '-', '.', '+'])
        .max_by_key(|part| part.len())
        .unwrap_or_default();
    let letters = part.as_bytes();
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

    /// Ends of keys, put together here so that no scanner takes this file for a leak.
    const TAIL: &str = "4fJ29dkF7jQ0x8LmP3vR6tYw";
    const LETTERS: &str = "qRtYbNmKjHgFdSaZxCvBwErT";

    #[test]
    fn keys_are_told_from_names() {
        for prefix in PREFIXES.iter().filter(|prefix| **prefix != "AKIA") {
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
            "Zx81kQ02mVb7LpR4tYw9Nc3J",
            "a8f3k2m9x4q7z1w6e5r0t8y3",
            "K7QX2M9PL4VN8RT3WY6ZB1CD",
            "AbCdEfGhIjKlMnOpQrStUvWx",
        ] {
            assert_eq!(find(key), Some(Look::Likely), "{key}");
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
}
