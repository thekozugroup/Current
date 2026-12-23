use super::*;

fn pick<'a>(given: &str, options: &[&'a str]) -> Option<&'a str> {
    let owned: Vec<String> = options.iter().map(|o| (*o).to_owned()).collect();
    option(given, &owned).map(|index| options[index])
}

const YES_NO: &[&str] = &["Yes", "No"];
const YES_LATER: &[&str] = &["Yes", "Yes, but later", "No"];
const STORES: &[&str] = &["Keep shopping there", "Shop there less", "Switch stores"];
const PRICE: &[&str] = &["+10%", "-10%", "No change"];
const YEARS: &[&str] = &["< 5 years", "> 5 years"];
const LANGUAGES: &[&str] = &["C", "C++", "C#"];
const THUMBS: &[&str] = &["👍", "👎"];
const SUPPORT: &[&str] = &["Support", "Not support"];
const PLANS: &[&str] = &["Plan A", "Plan B"];
const LIKELY: &[&str] = &["Likely", "Unlikely"];
const PRICES: &[&str] = &["$1.5", "$15", "$150"];

const HALVES: &[&str] = &["0.5", "5", "50"];
const GRADES: &[&str] = &["Grade A", "Grade A-", "Grade B"];

#[test]
fn dots_and_signs_at_the_edge_of_a_value_count() {
    let table: &[(&str, &[&str], Option<&str>)] = &[
        (".5", HALVES, Some("0.5")),
        ("I would say .5.", HALVES, Some("0.5")),
        ("(.5)", HALVES, Some("0.5")),
        ("0.5", &[".5", "5"], Some(".5")),
        (".5", &["5", "50"], None),
        ("-.5", HALVES, None),
        ("- .5", HALVES, None),
        (",5", HALVES, None),
        ("5", HALVES, Some("5")),
        (".5%", &["5%", "50%"], None),
        (".5 %", &["0.5%", "5%"], Some("0.5%")),
        ("-.5%", &["+0.5%", "-0.5%"], Some("-0.5%")),
        ("$.50", &["$0.50", "$50"], Some("$0.50")),
        ("$.50", &["$5", "$50"], None),
        ("-$.50", &["$0.50", "$50"], None),
        ("Grade A", GRADES, Some("Grade A")),
        ("Grade A-", GRADES, Some("Grade A-")),
        ("Grade A−", GRADES, Some("Grade A-")),
        ("Grade A–", GRADES, Some("Grade A-")),
        ("Grade A—", GRADES, Some("Grade A-")),
        ("Grade A -", GRADES, Some("Grade A-")),
        ("“Grade A−”", GRADES, Some("Grade A-")),
        ("Grade A−", &["Grade A", "Grade B"], None),
        ("Grade A–", &["Grade A", "Grade B"], None),
        ("Grade A+", &["Grade A", "Grade B"], None),
        ("Grade A＋", &["Grade A", "Grade B"], None),
        ("5%-", &["5%", "50%"], None),
        ("Yes — definitely", YES_NO, Some("Yes")),
        ("5'0", HALVES, None),
        ("5’0", HALVES, None),
        ("5'0", &["5'0", "50"], Some("5'0")),
        ("1'000", &["1000", "100"], Some("1000")),
        ("the 90's", &["90s", "80s"], Some("90s")),
    ];
    for (given, options, expected) in table {
        assert_eq!(pick(given, options), *expected, "{given:?} {options:?}");
    }
    for (given, min, max, expected) in [
        (".5", 0.0, 10.0, Some(0.5)),
        ("about .5", 0.0, 10.0, Some(0.5)),
        (".75", 0.0, 1.0, Some(0.75)),
        ("-.5", -5.0, 5.0, Some(-0.5)),
        ("−.5", -5.0, 5.0, Some(-0.5)),
        ("+.5", -5.0, 5.0, Some(0.5)),
        ("- .5", -5.0, 5.0, None),
        (".5", 1.0, 10.0, None),
        (",5", 0.0, 10.0, None),
        (".5.5", 0.0, 10.0, None),
        ("5-", 0.0, 10.0, None),
        ("5−", 0.0, 10.0, None),
        ("5 –", 0.0, 10.0, None),
        ("5+", 0.0, 10.0, None),
        ("5'0", 0.0, 100.0, None),
        ("5.", 0.0, 10.0, Some(5.0)),
        ("5", 0.0, 10.0, Some(5.0)),
    ] {
        assert_eq!(number(given, min, max), expected, "{given:?}");
    }
    assert!(mentions_value("It costs $.50 a cup.", "$0.50"));
    assert!(!mentions_value("It costs $50 a cup.", "$.50"));
}

#[test]
fn choices() {
    let table: &[(&str, &[&str], Option<&str>)] = &[
        // Symbols decide (B1).
        ("-10%", PRICE, Some("-10%")),
        ("+10%", PRICE, Some("+10%")),
        ("−10%", PRICE, Some("-10%")),
        ("\"-10%\"", PRICE, Some("-10%")),
        ("-10 %", PRICE, Some("-10%")),
        ("I would say -10%.", PRICE, Some("-10%")),
        ("10%", PRICE, None),
        ("- 10%", PRICE, None),
        ("20%", PRICE, None),
        ("C#", LANGUAGES, Some("C#")),
        ("c++", LANGUAGES, Some("C++")),
        ("C", LANGUAGES, Some("C")),
        ("I use C++ daily", LANGUAGES, None),
        ("C+", LANGUAGES, None),
        ("C", &["C#", "Java"], None),
        ("< 5 years", YEARS, Some("< 5 years")),
        ("<5 years", YEARS, Some("< 5 years")),
        ("> 5 Years", YEARS, Some("> 5 years")),
        ("5 years", YEARS, None),
        ("5 years", &["> 5 years", "1 year"], None),
        ("👍", THUMBS, Some("👍")),
        ("👎🏽", THUMBS, Some("👎")),
        ("👎 for me", THUMBS, None),
        ("👍👎", THUMBS, None),
        ("Yes", &["👍 Yes", "👎 No"], None),
        ("👎", &["👍 Yes", "👎 No"], None),
        ("★★", &["★", "★★", "★★★"], Some("★★")),
        ("$1.5", PRICES, Some("$1.5")),
        ("$15", PRICES, Some("$15")),
        ("15", PRICES, None),
        ("1.5", PRICES, None),
        ("$1", PRICES, None),
        ("$1,000", &["$1000", "$100"], Some("$1000")),
        ("B-", &["A", "B", "B-", "B+"], Some("B-")),
        ("?", &["!", "?"], Some("?")),
        // Case, quotes and wrapping.
        ("YES", YES_NO, Some("Yes")),
        (
            "KEEP SHOPPING THERE!!!",
            STORES,
            Some("Keep shopping there"),
        ),
        ("'No.'", YES_NO, Some("No")),
        ("“Switch stores”", STORES, Some("Switch stores")),
        ("**No**", YES_NO, Some("No")),
        (
            "  keep   shopping\nthere ",
            STORES,
            Some("Keep shopping there"),
        ),
        ("Answer: No", YES_NO, Some("No")),
        // Numbered answers.
        ("2) No", YES_NO, None),
        ("(2) No", YES_NO, None),
        ("1. No", YES_NO, None),
        ("b: Switch stores", STORES, None),
        ("2", YES_NO, None),
        ("Option 2", YES_NO, None),
        ("2) No", &["1", "2", "No"], None),
        // Explanations.
        ("Yes, because it is close to home.", YES_NO, None),
        ("No - I can't afford it", YES_NO, None),
        ("No, never", YES_NO, Some("No")),
        ("No I would keep things as they are", YES_NO, None),
        ("I would switch stores", STORES, Some("Switch stores")),
        ("Switch stores. The other one is not far.", STORES, None),
        (
            "Keep shopping there because it's not worth the drive",
            STORES,
            None,
        ),
        ("Not switch stores, keep shopping there", STORES, None),
        ("I'd keep shopping there, not switch stores", STORES, None),
        // Negations (M1).
        ("I would not switch stores", STORES, None),
        ("I wouldn't switch stores", STORES, None),
        ("I would never, ever switch stores", STORES, None),
        ("I no longer keep shopping there", STORES, None),
        ("Switch stores? Never.", STORES, None),
        ("Switch stores is not for me", STORES, None),
        ("There is no way I switch stores", STORES, None),
        ("I refuse to switch stores", STORES, None),
        ("Definitely not", &["Definitely", "No"], None),
        ("Definitely not, no", &["Definitely", "No"], None),
        ("not", SUPPORT, None),
        ("not support it", SUPPORT, None),
        ("I don't support it", SUPPORT, None),
        ("I cannot support it", SUPPORT, None),
        ("I support it", SUPPORT, None),
        ("unlikely", LIKELY, Some("Unlikely")),
        ("Very unlikely", LIKELY, None),
        ("not likely", LIKELY, None),
        ("not unlikely", LIKELY, None),
        (
            "close the library",
            &["Do not close the library", "Cut staff"],
            None,
        ),
        // Prefixes of each other.
        ("Yes", YES_LATER, Some("Yes")),
        ("yes but later", YES_LATER, Some("Yes, but later")),
        ("Yes, but later, when I have saved up", YES_LATER, None),
        ("Yes, later", YES_LATER, None),
        ("Yes. It is fair.", YES_LATER, None),
        // More than one, or none.
        ("Yes or no", YES_NO, None),
        ("Yes | No", YES_NO, None),
        ("yes and no", YES_NO, None),
        ("there", STORES, None),
        ("maybe", STORES, None),
        ("No idea", YES_NO, None),
        ("There is no way to tell", YES_NO, None),
        ("Nobody knows", YES_NO, None),
        ("Yesterday I would have", YES_NO, None),
        ("Nein", YES_NO, None),
        ("Да", YES_NO, None),
        ("Me quedo", STORES, None),
        ("不支持", &["支持", "反对"], None),
        ("反对", &["支持", "反对"], Some("反对")),
        ("OUI", &["Oui", "Non"], Some("Oui")),
        ("ÉCOLE", &["École", "Mairie"], Some("École")),
        ("", YES_NO, None),
        ("...", YES_NO, None),
        // Words around a choice.
        ("I'd probably go with Plan B", PLANS, Some("Plan B")),
        ("Switch stores, definitely", STORES, Some("Switch stores")),
        ("Switch stores is my answer", STORES, Some("Switch stores")),
        ("Switch stores, I would", STORES, Some("Switch stores")),
        ("No, I would", YES_NO, None),
        ("Would I switch stores?", STORES, None),
        ("Would I switch stores", STORES, None),
        ("I would switch stores?", STORES, None),
        ("Probably yes", &["Yes", "Yes, probably", "No"], None),
        ("I would say yes, I would say no", YES_NO, None),
        ("I would say yes. No", YES_NO, None),
        // A sign or a refusal beside a choice.
        ("-10", &["10", "100"], None),
        ("- 10", &["10", "100"], None),
        ("−10", &["10", "-10"], Some("-10")),
        ("+10", &["10", "100"], None),
        ("not 10", &["10", "100"], None),
        ("10", &["-10", "+10"], None),
        // Other words for yes and no.
        ("Yeah.", YES_NO, Some("Yes")),
        ("Nope", YES_NO, Some("No")),
        ("No way", YES_NO, Some("No")),
        ("Definitely not!", YES_NO, Some("No")),
        ("I'd say definitely not", YES_NO, Some("No")),
        ("No, I wouldn't", YES_NO, Some("No")),
        ("Absolutely", YES_NO, Some("Yes")),
        ("I definitely would, absolutely", YES_NO, Some("Yes")),
        ("No, absolutely", YES_NO, Some("No")),
        ("absolutely", &["No", "Yes"], Some("Yes")),
        ("nope", &["Yeah", "Nah"], Some("Nah")),
        ("Yeah no", YES_NO, None),
        ("Definitely not my answer", YES_NO, None),
        ("Absolutely. Not", YES_NO, None),
        ("Yeah", &["Yes", "No", "Not sure"], None),
        ("Nope", STORES, None),
        ("Absolutely", &["Yes", "Yeah"], None),
        // Spelling.
        ("cafe\u{301}", &["Café", "Bar"], Some("Café")),
        ("ＹＥＳ", YES_NO, Some("Yes")),
        ("STRASSE", &["Straße", "Weg"], Some("Straße")),
        ("m²", &["m2", "m²"], Some("m²")),
        ("2", &["²", "3"], None),
        ("1½", &["11/2", "3"], None),
        ("Ja\u{ad}\u{200b}", &["Ja", "Nein"], Some("Ja")),
        ("Υes", YES_NO, None),
        // Shortened.
        ("switch", STORES, None),
        ("B", PLANS, None),
        ("a", PLANS, None),
        ("plan", PLANS, None),
        ("the", &["Close the library", "Cut staff"], None),
    ];
    for (given, options, want) in table {
        assert_eq!(pick(given, options), *want, "{given:?} from {options:?}");
    }
    // Every option is its own answer, however it is decorated.
    for options in [
        YES_NO, YES_LATER, STORES, PRICE, YEARS, LANGUAGES, THUMBS, SUPPORT, PLANS, LIKELY, PRICES,
    ] {
        for option in options {
            for given in [
                (*option).to_owned(),
                option.to_uppercase(),
                format!("\"{option}\""),
                format!("  {option}."),
                format!("I would say {option}."),
                format!("Answer: {option}"),
                format!("My final choice is \"{option}\""),
            ] {
                assert_eq!(pick(&given, options), Some(*option), "{given:?}");
            }
        }
    }
}

#[test]
fn stances() {
    for (label, value) in STANCES {
        for given in [
            label.to_owned(),
            label.to_uppercase(),
            label.replace(' ', "_"),
            format!("\"{label}\"."),
        ] {
            assert_eq!(stance(&given), Some(value), "{given:?}");
        }
    }
    let table: &[(&str, Option<f64>)] = &[
        ("do not support", None),
        ("I don't agree", None),
        ("not in favour", None),
        ("unsupportive", None),
        ("cannot accept", None),
        ("not opposed", None),
        ("not against it", None),
        ("no longer support", None),
        ("never support", None),
        ("not strongly support", None),
        ("1", None),
        ("2", None),
        ("7", None),
        ("4/7", None),
        ("0.4", None),
        ("-0.4", None),
        ("+1", None),
        ("3 - neutral", None),
        ("7) strongly support", None),
        ("Somewhat opposed", Some(-0.33)),
        ("I disagree", Some(-0.67)),
        ("strongly against it", Some(-1.0)),
        ("I support it", Some(0.67)),
        ("support it strongly", Some(1.0)),
        ("support, but not strongly", None),
        ("strongly support, no question", None),
        ("neither support nor oppose", Some(0.0)),
        ("neutral, leaning support", None),
        ("support / oppose", None),
        ("oppose or support", None),
        ("not neutral", None),
        ("undecided", Some(0.0)),
        ("lehne ab", None),
        ("banana", None),
        ("", None),
        (
            "My neighbour told me that the people who oppose this are loud",
            None,
        ),
    ];
    for (given, want) in table {
        assert_eq!(stance(given), *want, "{given:?}");
    }
}

#[test]
fn sentiments() {
    for (label, value) in SENTIMENTS {
        assert_eq!(sentiment(label), Some(value));
        assert_eq!(sentiment(&label.to_uppercase()), Some(value));
    }
    for (given, want) in [
        ("not positive", None),
        ("not very positive", None),
        ("non-negative?", None),
        ("both positive and negative", None),
        ("mostly positive", Some(0.5)),
        ("neutral", Some(0.0)),
        ("0.5", None),
        ("-1", None),
        ("positively thrilled", None),
        ("positiv", None),
    ] {
        assert_eq!(sentiment(given), want, "{given:?}");
    }
}

#[test]
fn confidences() {
    for (given, want) in [
        ("Low", Some(0.25)),
        ("medium", Some(0.5)),
        ("HIGH", Some(0.85)),
        ("uncertain", Some(0.25)),
        ("very unsure", Some(0.25)),
        ("very sure", Some(0.85)),
        ("fairly confident", Some(0.5)),
        ("not very confident", None),
        ("not high", None),
        ("not sure", None),
        ("medium to high", None),
        ("low, not high", None),
        ("0.3", None),
        ("85%", None),
        ("7", None),
        ("highway", None),
        ("hoch", None),
    ] {
        assert_eq!(confidence(given), want, "{given:?}");
    }
}

#[test]
fn emotions() {
    for emotion_ in Emotion::ALL {
        assert_eq!(emotion(emotion_.as_str()), Some(emotion_));
        assert_eq!(emotion(&emotion_.as_str().to_uppercase()), Some(emotion_));
    }
    for (given, want) in [
        ("unhappy", None),
        ("dissatisfied", None),
        ("uninterested", None),
        ("not angry", None),
        ("no longer hopeful", None),
        ("hopeful but anxious", None),
        ("I am worried.", Some(Emotion::Anxious)),
        ("very excited!", Some(Emotion::Enthusiastic)),
        ("sceptical", Some(Emotion::Skeptical)),
        ("hopeless", None),
        ("purple", None),
        ("😡", None),
        ("3", None),
    ] {
        assert_eq!(emotion(given), want, "{given:?}");
    }
}

#[test]
fn numbers() {
    for (given, min, max, want) in [
        ("7", 0.0, 10.0, Some(7.0)),
        ("7.5", 0.0, 10.0, Some(7.5)),
        ("about 7", 0.0, 10.0, Some(7.0)),
        ("7 (I trust them)", 0.0, 10.0, None),
        ("minus 7", -10.0, 10.0, None),
        ("1.000", 0.0, 1000.0, None),
        ("I have 3 children", 0.0, 10.0, None),
        ("7?", 0.0, 10.0, None),
        ("7/10", 0.0, 10.0, Some(7.0)),
        ("7 out of 10", 0.0, 10.0, Some(7.0)),
        ("4/7", 0.0, 10.0, None),
        ("7 of 100", 0.0, 10.0, None),
        ("14/10", 0.0, 10.0, None),
        ("6 or 7", 0.0, 10.0, None),
        ("5-6", 0.0, 10.0, None),
        ("> 7", 0.0, 10.0, None),
        ("not 7", 0.0, 10.0, None),
        ("more than 7", 0.0, 10.0, None),
        ("-5", -10.0, 10.0, Some(-5.0)),
        ("+5", -10.0, 10.0, Some(5.0)),
        ("-5", 0.0, 10.0, None),
        ("70", 0.0, 10.0, None),
        ("70%", 0.0, 100.0, Some(70.0)),
        ("7%", 0.0, 10.0, None),
        ("1,000", 0.0, 5000.0, Some(1000.0)),
        ("$40", 0.0, 100.0, Some(40.0)),
        ("seven", 0.0, 10.0, None),
        ("7th", 0.0, 10.0, None),
        ("1..2", 0.0, 10.0, None),
        ("", 0.0, 10.0, None),
    ] {
        assert_eq!(number(given, min, max), want, "{given:?}");
    }
}

#[test]
fn options_that_cannot_be_told_apart_are_found() {
    let check =
        |options: &[&str]| confusable(&options.iter().map(|o| (*o).to_owned()).collect::<Vec<_>>());
    assert_eq!(check(&["Yes", "No", "yes!"]), Some((0, 2)));
    assert_eq!(check(&["Keep it", "\"keep  it\""]), Some((0, 1)));
    assert_eq!(check(&["Don't", "Do not"]), Some((0, 1)));
    assert_eq!(check(&["−5%", "-5%"]), Some((0, 1)));
    for options in [
        PRICE,
        YEARS,
        LANGUAGES,
        THUMBS,
        YES_LATER,
        PRICES,
        &["?", "!"],
        &["B", "B-", "B+"],
    ] {
        assert_eq!(check(options), None, "{options:?}");
    }
}

#[test]
fn values_are_found_in_statements() {
    for (statement, value, want) in [
        ("The cafe should charge 4.50 for coffee.", "$4.50", true),
        (
            "The cafe should charge $4.5 for coffee.",
            "4.50 a cup, up from 3.80",
            true,
        ),
        ("The fee should be $55.", "$55", true),
        ("The fee should be $550.", "$55", false),
        ("The proposed fee is fair.", "$55", false),
        (
            "The co-op should be open until 23:00.",
            "7:00 to 23:00",
            true,
        ),
        ("Members should pay 1,000 a year.", "$1000", true),
        (
            "The library should close on Sundays.",
            "Closed on Sundays",
            false,
        ),
        (
            "Parking should be free on Fridays.",
            "free on Fridays",
            true,
        ),
        ("The city should do it.", "Yes", false),
        ("The city should do it.", "", false),
    ] {
        assert_eq!(
            mentions_value(statement, value),
            want,
            "{statement} / {value}"
        );
    }
    for (statement, old, new, want) in [
        ("Charge 4.50.", "4.50", "9.00", true),
        ("Charge 4.50.", "4.50", "$4.5", false),
        // Only the part that changed counts.
        (
            "Go up from 3.80.",
            "4.50, up from 3.80",
            "5, up from 3.80",
            false,
        ),
        (
            "Go from 3.80 to 4.50.",
            "4.50, up from 3.80",
            "5, up from 3.80",
            true,
        ),
        (
            "Free on Fridays.",
            "free on Fridays",
            "Free on Fridays",
            false,
        ),
        (
            "Free on Fridays.",
            "free on Fridays",
            "free on Mondays",
            true,
        ),
    ] {
        let got = outdated_value(statement, old, Some(new));
        assert_eq!(got, want, "{statement} / {old} > {new}");
    }
}
