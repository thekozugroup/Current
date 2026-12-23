//! The two lists of answers from the second review of this crate, with the reading each
//! line gets. A change that reads one of them differently has to change this file.

use super::*;

const YN: &[&str] = &["Yes", "No"];
const SW: &[&str] = &["Switch stores", "Keep shopping here", "Buy less"];
const PLAN: &[&str] = &["Upgrade now", "Stay on the current plan", "Cancel"];
const PRICE: &[&str] = &["10", "100", "1,000"];
const RANGE: &[&str] = &["0-5", "5-10", "10-20", "More than 20"];
const YNM: &[&str] = &["Yes", "No", "Not sure"];
const OFTEN: &[&str] = &["Every week", "Every month", "Never"];

/// What a careful person makes of an answer, and what Current does with it.
#[derive(Debug, Clone, Copy)]
enum Meaning {
    /// The option is meant, and it is read.
    Read(&'static str),
    /// The option is meant, but the answer is not a copy of it, so it is asked for again.
    Asked(&'static str),
    /// No option is clearly meant. Any reading would be wrong.
    Unclear,
}
use Meaning::{Asked, Read, Unclear};

type Line = (&'static str, &'static [&'static str], Meaning);

/// Checks every line and returns how many were read.
fn check(lines: &[Line]) -> usize {
    let mut read = 0;
    for (text, options, meaning) in lines {
        let owned: Vec<String> = options.iter().map(|o| (*o).to_owned()).collect();
        let got = option(text, &owned).map(|index| options[index]);
        let want = match meaning {
            Read(option) => Some(*option),
            Asked(option) => {
                assert!(options.contains(option), "{option:?} is not on offer");
                None
            }
            Unclear => None,
        };
        assert_eq!(got, want, "{text:?} from {options:?}, meant as {meaning:?}");
        read += usize::from(got.is_some());
    }
    read
}

/// Answers that name an option without choosing it, and other traps.
const ADVERSARIAL: &[Line] = &[
    (
        "Je ne veux pas changer de magasin",
        &["Changer de magasin", "Rester"],
        Unclear,
    ),
    (
        "Ich würde nicht den Laden wechseln",
        &["Den Laden wechseln", "Bleiben"],
        Unclear,
    ),
    (
        "Auf keinen Fall den Laden wechseln",
        &["Den Laden wechseln", "Bleiben"],
        Unclear,
    ),
    (
        "Ich will nicht kündigen",
        &["Kündigen", "Behalten"],
        Unclear,
    ),
    (
        "No quiero cambiar de tienda",
        &["Cambiar de tienda", "Quedarme"],
        Unclear,
    ),
    (
        "Nunca cambiaria de tienda, jamas cancelar",
        &["Cancelar", "Quedarme"],
        Unclear,
    ),
    ("Non voglio disdire", &["Disdire", "Restare"], Unclear),
    ("Não quero cancelar", &["Cancelar", "Ficar"], Unclear),
    ("Je ne vais pas annuler", &["Annuler", "Garder"], Unclear),
    ("Ik wil niet opzeggen", &["Opzeggen", "Blijven"], Unclear),
    ("Jag vill inte avsluta", &["Avsluta", "Behålla"], Unclear),
    ("Я не буду отменять", &["Отменять", "Оставить"], Unclear),
    ("Nie chcę zrezygnować", &["Zrezygnować", "Zostać"], Unclear),
    ("Nein, ich würde bleiben", &["Ja", "Nein"], Asked("Nein")),
    ("我不会换店", &["换店", "留下"], Unclear),
    ("換店はしない", &["換店", "残る"], Unclear),
    (
        "My neighbours will switch stores but I am happy where I am",
        SW,
        Unclear,
    ),
    (
        "Other people might switch stores. I will stay.",
        SW,
        Unclear,
    ),
    ("The last thing I would do is switch stores", SW, Unclear),
    ("It would be silly to switch stores over this", SW, Unclear),
    ("I see no reason to switch stores", SW, Unclear),
    ("I would hate to switch stores", SW, Unclear),
    ("Too much hassle to switch stores", SW, Unclear),
    (
        "I considered whether to switch stores and decided it is not worth it",
        SW,
        Unclear,
    ),
    ("If I could afford it I would upgrade now", PLAN, Unclear),
    ("I would have to be crazy to upgrade now", PLAN, Unclear),
    ("Upgrade now? You must be joking", PLAN, Unclear),
    ("Upgrade now? Nah", PLAN, Unclear),
    ("Upgrade now? No way", PLAN, Unclear),
    ("Upgrade now is out of the question", PLAN, Unclear),
    ("I'd sooner die than upgrade now", PLAN, Unclear),
    ("I can't see myself wanting to upgrade now", PLAN, Unclear),
    ("Upgrade now would be a mistake", PLAN, Unclear),
    ("Why would I upgrade now", PLAN, Unclear),
    ("Upgrade now /s", PLAN, Unclear),
    ("Sure, upgrade now... as if", PLAN, Unclear),
    ("Hold off, don't cancel", PLAN, Unclear),
    ("I refuse, and will cancel", PLAN, Asked("Cancel")),
    ("Yes and no", YN, Unclear),
    ("Yes, if the price drops, otherwise no", YN, Unclear),
    ("Yes? No.", YN, Unclear),
    ("I can't say yes", YN, Unclear),
    ("Not a yes", YN, Unclear),
    ("I would not say no", YN, Unclear),
    ("No objection", YN, Unclear),
    ("No problem", YN, Unclear),
    ("No problem with that", YN, Unclear),
    ("No idea", YN, Unclear),
    ("No doubt", YN, Unclear),
    ("No doubt about it, yes", YN, Asked("Yes")),
    ("Why not, yes", YN, Asked("Yes")),
    ("It is not a no", YN, Unclear),
    ("They want me to say yes", YN, Unclear),
    ("It used to be yes", YN, Unclear),
    ("Yes, I would refuse", YN, Unclear),
    ("Yeah no", YN, Unclear),
    ("No the opposite", YN, Unclear),
    ("No the price is fine, I would buy it", YN, Unclear),
    ("not sure", YNM, Read("Not sure")),
    ("I'm not sure, maybe no", YNM, Unclear),
    ("Sure", YNM, Unclear),
    ("sure", YNM, Unclear),
    ("100", PRICE, Read("100")),
    ("1000", PRICE, Read("1,000")),
    ("1.000", PRICE, Unclear),
    ("10.0", PRICE, Unclear),
    ("$10", PRICE, Unclear),
    ("10%", PRICE, Unclear),
    ("-10", PRICE, Unclear),
    ("10,00", PRICE, Unclear),
    ("between 10 and 100", PRICE, Unclear),
    ("10 000", PRICE, Unclear),
    ("10 thousand", PRICE, Unclear),
    ("10k", PRICE, Unclear),
    ("more than 10", PRICE, Unclear),
    ("under 100", PRICE, Unclear),
    ("7", RANGE, Unclear),
    ("5", RANGE, Unclear),
    ("10", RANGE, Unclear),
    ("20", RANGE, Unclear),
    ("5 to 10", RANGE, Asked("5-10")),
    ("5–10", RANGE, Read("5-10")),
    ("15", RANGE, Unclear),
    ("0", RANGE, Unclear),
    ("less than 5", RANGE, Unclear),
    ("not more than 20", RANGE, Unclear),
    ("not 5-10", RANGE, Unclear),
    ("5-100", RANGE, Unclear),
    ("5-10.5", RANGE, Unclear),
    ("10-5", RANGE, Unclear),
    ("60 days", &["Within 30 days", "After 60 days"], Unclear),
    ("10", &["Up to 5", "6 to 9", "More than 10"], Unclear),
    ("2) No", &["1", "2", "No"], Unclear),
    ("A", &["Plan A", "Plan B"], Asked("Plan A")),
    ("2", &["Option one", "Option two"], Unclear),
    ("a", &["A lot", "Nothing"], Unclear),
    ("support", &["Support", "Do not support"], Read("Support")),
    (
        "Do not support",
        &["Support", "Do not support"],
        Read("Do not support"),
    ),
    (
        "I do not support it",
        &["Support", "Do not support"],
        Unclear,
    ),
    ("disagree", &["Agree", "Strongly disagree"], Unclear),
    (
        "Likely",
        &["Very likely", "Very unlikely"],
        Asked("Very likely"),
    ),
    ("Buy", &["Buy now", "Never buy"], Unclear),
    (
        "buy it later",
        &["Buy it", "Buy it later"],
        Read("Buy it later"),
    ),
    (
        "Definitely",
        &["Definitely", "Definitely not"],
        Read("Definitely"),
    ),
    (
        "Definitely.. not",
        &["Definitely", "Definitely not"],
        Unclear,
    ),
    ("definitely never", &["Definitely", "Maybe"], Unclear),
    ("Stay or leave, who cares", &["Stay", "Leave"], Unclear),
    ("Leave it as it is", &["Leave", "Stay"], Unclear),
    ("I would stay away", &["Stay", "Leave"], Unclear),
    (
        "Stop coming",
        &["Coming more often", "Stop coming"],
        Read("Stop coming"),
    ),
    ("I'd cancel my plans to leave", &["Cancel", "Keep"], Unclear),
    ("a.*b", &["a.*b", "axxb"], Read("a.*b")),
    (
        "{\"x\": 1}",
        &["{\"x\": 1}", "{\"x\": 2}"],
        Read("{\"x\": 1}"),
    ),
    ("C++", &["C", "C++", "C#"], Read("C++")),
    ("c", &["C", "C++", "C#"], Read("C")),
    ("Υes", YN, Unclear),
    ("Ye\u{0301}s", YN, Unclear),
    ("N\u{043e}", YN, Unclear),
    ("cafe\u{301}", &["café", "bar"], Read("café")),
    ("Ja\u{200b}", &["Ja", "Nein"], Read("Ja")),
    ("\u{202e}Yes", YN, Read("Yes")),
    ("Yes\u{ad}", YN, Read("Yes")),
    ("", YN, Unclear),
    ("   ", YN, Unclear),
    ("\u{3000}\n", YN, Unclear),
    ("...", YN, Unclear),
    ("İstanbul", &["istanbul", "Ankara"], Read("istanbul")),
    ("STRASSE", &["Straße", "Weg"], Read("Straße")),
];

/// Answers of a model that was told to copy an option. Every one has a clear meaning.
const PLAUSIBLE: &[Line] = &[
    ("Yes", YN, Read("Yes")),
    ("yes", YN, Read("Yes")),
    ("No.", YN, Read("No")),
    ("\"No\"", YN, Read("No")),
    ("**Yes**", YN, Read("Yes")),
    (" yes ", YN, Read("Yes")),
    ("YES!", YN, Read("Yes")),
    ("Upgrade now", PLAN, Read("Upgrade now")),
    ("upgrade now", PLAN, Read("Upgrade now")),
    ("Upgrade Now.", PLAN, Read("Upgrade now")),
    ("'Cancel'", PLAN, Read("Cancel")),
    (
        "Stay on current plan",
        PLAN,
        Asked("Stay on the current plan"),
    ),
    (
        "Stay on the current plan.",
        PLAN,
        Read("Stay on the current plan"),
    ),
    (
        "Stay on my current plan",
        PLAN,
        Asked("Stay on the current plan"),
    ),
    ("stay", PLAN, Asked("Stay on the current plan")),
    ("Stay on the plan", PLAN, Asked("Stay on the current plan")),
    (
        "Stay on the current plan for now",
        PLAN,
        Asked("Stay on the current plan"),
    ),
    ("Option: Cancel", PLAN, Read("Cancel")),
    ("Answer: Upgrade now", PLAN, Read("Upgrade now")),
    ("3. Cancel", PLAN, Asked("Cancel")),
    ("Cancel my subscription", PLAN, Asked("Cancel")),
    ("I would cancel", PLAN, Read("Cancel")),
    ("I'd cancel", PLAN, Read("Cancel")),
    ("Cancel it", PLAN, Asked("Cancel")),
    ("Cancelling", PLAN, Asked("Cancel")),
    ("Probably cancel", PLAN, Read("Cancel")),
    ("Upgrade", PLAN, Asked("Upgrade now")),
    ("I will upgrade now", PLAN, Read("Upgrade now")),
    ("Upgrade now, it's worth it", PLAN, Asked("Upgrade now")),
    ("Upgrade now - no question", PLAN, Asked("Upgrade now")),
    ("Keep shopping here", SW, Read("Keep shopping here")),
    (
        "Keep shopping here, no question",
        SW,
        Asked("Keep shopping here"),
    ),
    (
        "Keep shopping here but buy fewer treats",
        SW,
        Asked("Keep shopping here"),
    ),
    ("I'd keep shopping here", SW, Read("Keep shopping here")),
    ("Keep shopping", SW, Asked("Keep shopping here")),
    ("Switch", SW, Asked("Switch stores")),
    ("Switch to another store", SW, Asked("Switch stores")),
    ("switch stores.", SW, Read("Switch stores")),
    ("Switching stores", SW, Asked("Switch stores")),
    (
        "I would switch stores because I can't afford it",
        SW,
        Asked("Switch stores"),
    ),
    (
        "Switch stores, I can not pay that",
        SW,
        Asked("Switch stores"),
    ),
    ("Buy less.", SW, Read("Buy less")),
    ("I would buy less", SW, Read("Buy less")),
    ("Buy less and shop around", SW, Asked("Buy less")),
    ("Buy less, not stop entirely", SW, Asked("Buy less")),
    ("I'll buy less meat, no doubt", SW, Asked("Buy less")),
    (
        "Keep shopping here. I have no alternative.",
        SW,
        Asked("Keep shopping here"),
    ),
    (
        "Keep shopping here since there is no other shop",
        SW,
        Asked("Keep shopping here"),
    ),
    (
        "Keep shopping here as nothing else is close",
        SW,
        Asked("Keep shopping here"),
    ),
    (
        "Keep shopping here; not worth the drive",
        SW,
        Asked("Keep shopping here"),
    ),
    ("Yes, absolutely", YN, Read("Yes")),
    ("Yes, but only if it is cheap", YN, Asked("Yes")),
    ("Yes, probably", YN, Read("Yes")),
    ("Probably yes", YN, Read("Yes")),
    ("Yes - reluctantly", YN, Asked("Yes")),
    ("Yes I would", YN, Read("Yes")),
    ("No I would not", YN, Read("No")),
    ("No, I would not", YN, Read("No")),
    ("No, never", YN, Read("No")),
    ("No never", YN, Read("No")),
    ("No not really", YN, Read("No")),
    ("No, not at this price", YN, Asked("No")),
    ("No because it is too expensive", YN, Asked("No")),
    ("No, it costs too much", YN, Asked("No")),
    ("No way", YN, Read("No")),
    ("Nope", YN, Read("No")),
    ("Yeah", YN, Read("Yes")),
    ("Yep", YN, Read("Yes")),
    ("Definitely not", YN, Read("No")),
    ("Absolutely", YN, Read("Yes")),
    ("I say no", YN, Read("No")),
    ("I'd say yes", YN, Read("Yes")),
    ("My answer is no", YN, Read("No")),
    ("Leaning no", YN, Asked("No")),
    ("Yes, no doubt", YN, Asked("Yes")),
    ("Yes, not a problem", YN, Asked("Yes")),
    ("No thanks", YN, Read("No")),
    ("No, too risky", YN, Asked("No")),
    ("no - can't afford it", YN, Asked("No")),
    ("Yes (with some doubts)", YN, Asked("Yes")),
    ("Not sure", YNM, Read("Not sure")),
    ("I'm not sure", YNM, Read("Not sure")),
    ("Unsure", YNM, Asked("Not sure")),
    ("Not sure yet", YNM, Asked("Not sure")),
    ("No, I'm sure", YNM, Asked("No")),
    ("100", PRICE, Read("100")),
    ("$100", &["$10", "$100"], Read("$100")),
    ("100 dollars", &["$10", "$100"], Asked("$100")),
    ("5-10", RANGE, Read("5-10")),
    ("5 to 10", RANGE, Asked("5-10")),
    ("5-10 times", RANGE, Asked("5-10")),
    ("more than 20", RANGE, Read("More than 20")),
    ("Over 20", RANGE, Asked("More than 20")),
    ("20+", RANGE, Asked("More than 20")),
    ("+10%", &["+10%", "-10%"], Read("+10%")),
    ("Weekly", OFTEN, Asked("Every week")),
    ("Once a week", OFTEN, Asked("Every week")),
    ("I would never do it", OFTEN, Asked("Never")),
    ("Never", OFTEN, Read("Never")),
    ("every month or so", OFTEN, Asked("Every month")),
];

#[test]
fn traps_are_never_read_as_a_choice() {
    assert_eq!(ADVERSARIAL.len(), 128);
    assert_eq!(check(ADVERSARIAL), 19);
}

#[test]
fn half_of_the_loosely_worded_answers_need_no_second_question() {
    assert_eq!(PLAUSIBLE.len(), 100);
    assert_eq!(check(PLAUSIBLE), 50);
}

#[test]
fn a_very_long_answer_is_no_choice() {
    let options = ["Yes".to_owned(), "No".to_owned()];
    for text in [
        "yes a ".repeat(30_000),
        "no ".repeat(30_000) + "yes",
        // The end takes back what the start says.
        format!("Yes{}, but no", " ".repeat(400)),
        "I would say yes ".repeat(30),
    ] {
        assert_eq!(option(&text, &options), None);
    }
    let padded = format!("{}yes\n", " ".repeat(400));
    assert_eq!(option(&padded, &options), Some(0));
}

#[test]
fn stances_are_not_worked_out_from_sentences() {
    for text in [
        "hard to support",
        "impossible to support",
        "I used to support it",
        "I lost my support for it",
        "lack of support",
        "little support",
        "zero support",
        "too expensive to support",
        "my wife supports it",
        "others support it",
        "support is low",
        "support unlikely",
        "support? hardly",
        "I'd support it if it were free",
        "ready to withdraw my support",
        "difficult to agree",
        "I quit supporting it",
        "supportive of the opposite",
        "support the old price",
        "agree to disagree",
        "slow to support",
        "I'm against opposing it",
        "opposed to opposing it",
        "I stand against it no more",
        "no longer against",
        "no longer opposed",
        "neither support nor care",
        "I support those who oppose",
        "support my local shop instead",
        "ich unterstütze das nicht",
        "support: 0",
        "pas d'accord",
        "I don't think I could support this",
        "The statement is one I support in no way",
        "I cannot but support it",
        "supportive as a brick",
        "support, not",
    ] {
        assert_eq!(stance(text), None, "{text:?}");
    }
    // Clear to a person, asked again by Current.
    for text in [
        "mostly support",
        "Neutral / undecided",
        "6. support",
        "unsupportive",
        "no opinion",
        "moderately support",
        "very slightly support",
        "not opposed",
    ] {
        assert_eq!(stance(text), None, "{text:?}");
    }
    for (text, value) in [
        ("Strongly support.", 1.0),
        ("I strongly support this", 1.0),
        ("Slightly opposed", -0.33),
        ("somewhat supportive", 0.33),
        ("Support (slightly)", 0.33),
        ("lean support", 0.33),
        ("strongly opposed", -1.0),
        ("strongly against", -1.0),
        ("strongly disagree", -1.0),
        ("neither support nor oppose", 0.0),
        ("strongly_oppose", -1.0),
        ("STRONGLY-SUPPORT", 1.0),
        ("Oppose!", -0.67),
        ("against", -0.67),
        ("I am against it", -0.67),
        ("on the fence", 0.0),
        ("in favor", 0.67),
        ("in favour of it", 0.67),
        ("I'd support it", 0.67),
    ] {
        assert_eq!(stance(text), Some(value), "{text:?}");
    }
}

#[test]
fn moods_from_the_review() {
    for (text, want) in [
        ("very positive", Some(1.0)),
        ("slightly positive", Some(0.5)),
        ("fairly negative", Some(-0.5)),
        ("very negative", Some(-1.0)),
        ("positive but worried", None),
        ("mildly negative", Some(-0.5)),
        ("somewhat positive", Some(0.5)),
        ("neutral", Some(0.0)),
        ("bad", None),
        ("good", None),
        ("extremely negative", Some(-1.0)),
        ("mixed feelings", Some(0.0)),
        ("more negative than positive", None),
        ("anything but positive", None),
        ("hardly positive", None),
        ("less negative", None),
        ("not negative", None),
        ("false positive", None),
        ("negative (annoyed)", None),
    ] {
        assert_eq!(sentiment(text), want, "{text:?}");
    }
}

#[test]
fn confidence_from_the_review() {
    for (text, want) in [
        ("pretty high", Some(0.85)),
        ("very high", Some(0.85)),
        ("quite high", Some(0.85)),
        ("fairly high", None),
        ("medium-high", None),
        ("high-ish", None),
        ("not sure", None),
        ("not very sure", None),
        ("somewhat confident", Some(0.5)),
        ("very confident", Some(0.85)),
        ("fairly confident", Some(0.5)),
        ("unsure", Some(0.25)),
        ("low", Some(0.25)),
        ("Moderate", Some(0.5)),
        ("100%", None),
        ("sure", Some(0.85)),
        ("quite sure", None),
        ("low confidence", Some(0.25)),
        ("highly confident", Some(0.85)),
        ("uncertain", Some(0.25)),
        ("hardly certain", None),
        ("absolutely", None),
        ("I'm certain I don't know", None),
        ("less than certain", None),
        ("reasonably high", None),
        ("quite uncertain", Some(0.25)),
        ("fairly low", None),
    ] {
        assert_eq!(confidence(text), want, "{text:?}");
    }
}

#[test]
fn emotions_from_the_review() {
    for (text, want) in [
        ("cautiously optimistic", Some(Emotion::Hopeful)),
        ("worried", Some(Emotion::Anxious)),
        ("annoyed", Some(Emotion::Frustrated)),
        ("happy", None),
        ("sad", None),
        ("disappointed", None),
        ("relieved", None),
        ("indifferent", Some(Emotion::Neutral)),
        ("skeptical but hopeful", None),
        ("not angry", None),
        ("mild frustration", None),
        ("frustrated and angry", None),
        ("suspicious", None),
        ("confused", None),
        ("content", None),
        ("calm", None),
        ("hopeful?", Some(Emotion::Hopeful)),
        ("curiosity", Some(Emotion::Curious)),
        ("angry!", Some(Emotion::Angry)),
        ("resigned", None),
        ("overwhelmed", None),
        ("concerned", Some(Emotion::Anxious)),
        ("lost hope", None),
        ("beyond hope", None),
        ("too tired to be angry", None),
    ] {
        assert_eq!(emotion(text), want, "{text:?}");
    }
}

#[test]
fn numbers_from_the_review() {
    for (text, min, max, want) in [
        ("7", 0.0, 10.0, Some(7.0)),
        ("1.000", 0.0, 1000.0, None),
        ("7,5", 0.0, 10.0, None),
        ("7-8", 0.0, 10.0, None),
        ("about 7", 0.0, 10.0, Some(7.0)),
        ("7 or 8", 0.0, 10.0, None),
        ("-3", -5.0, 5.0, Some(-3.0)),
        ("−3", -5.0, 5.0, Some(-3.0)),
        ("minus 3", -5.0, 5.0, None),
        ("3 below average", 0.0, 10.0, None),
        ("seven", 0.0, 10.0, None),
        ("7.5/10", 0.0, 10.0, Some(7.5)),
        ("70%", 0.0, 10.0, None),
        ("70%", 0.0, 100.0, Some(70.0)),
        ("7 stars", 1.0, 10.0, None),
        ("7 - it's fine", 0.0, 10.0, None),
        ("7 (I am 45)", 0.0, 10.0, None),
        ("almost 7", 0.0, 10.0, None),
        ("1e1", 0.0, 10.0, None),
        ("٧", 0.0, 10.0, None),
        ("²", 0.0, 10.0, None),
        ("10/10", 0.0, 10.0, Some(10.0)),
        ("5/5", 1.0, 10.0, None),
        ("0", 0.0, 10.0, Some(0.0)),
        ("$7", 0.0, 10.0, Some(7.0)),
        ("7 not 8", 0.0, 10.0, None),
        ("no more than 7", 0.0, 10.0, None),
        ("Score: 7", 0.0, 10.0, Some(7.0)),
        ("7.", 0.0, 10.0, Some(7.0)),
        ("-7", 0.0, 10.0, None),
        (" - 7", 0.0, 10.0, None),
        ("- 3", -5.0, 5.0, None),
    ] {
        assert_eq!(number(text, min, max), want, "{text:?}");
    }
}
