//! This browser's name in Ardia's own words: "Quit Ardia" is "Quit savannardia". Only texts known to be
//! Ardia's are changed, whole ones, so a page or a bookmark called Ardia keeps its name.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::i18n::{Locale, entries};

const ARDIA: &str = "Ardia";
pub const OURS: &str = "savannardia";

/// What the question says when a program asks to control the browser.
pub const WANTS_CONTROL: &str = "A program wants to control savannardia";
pub const WHAT_IT_CAN_DO: &str = "It could open, read and change your tabs and pages, with your logins, as the savannardia command can.";
pub const ONLY_ONCE: &str = "savannardia can't recognize this program next time, so it can only be allowed once.";

/// Ardia's texts that aren't in its translations.
const MORE: &[&str] = &[
    "About Ardia",
    "A program that isn't part of Ardia asks before it can control Ardia. The ones you allowed for 30 minutes or always are listed here. You haven't allowed any.",
    "Ardia control: the ardia command and programs you let in can use every tab and page, your signed-in sites, and uploads and downloads",
    "Subprocesses: Puts the ardia command on your PATH so terminals, scripts and agents can run it even while Ardia is closed",
    "Are you sure you want to quit Ardia?",
    "Ardia couldn't start",
    "Ardia is already open",
    "Ardia Data & Config",
    "Lets it read and write Ardia's internal data and config folders (profiles, sessions, history, favicons).",
    "Lets it call Ardia's Chromium and WebKit engine services directly.",
    "How are you liking Ardia?",
    "Help fix Ardia?",
    "Help improve Ardia",
    "Welcome to Ardia",
    "In a small Little Ardia window",
    "When Ardia reopens",
    "Try Ardia as default for seven days",
    "Ardia stays in the Dock after you quit.",
    "Ardia appears in the Dock only while it’s running.",
    "Links from other apps open in Ardia.",
    "Links open in Ardia during your seven-day trial.",
    "Ardia opens from the Dock.",
    "Ardia opens automatically when you sign in.",
    "When you sign in, Ardia stays closed.",
    "Little Ardia navigation",
    "Open Links from Other Apps in Little Ardia",
];

/// What does mean Ardia: its phone app, its servers and its release notes.
const ARDIAS: &[&str] = &["report server", "Phone, open Ardia", "phone, open Ardia", "What's new in Ardia"];

static NAMES: LazyLock<HashMap<&'static str, String>> = LazyLock::new(|| {
    let known = entries(Locale::SimplifiedChinese);
    let kept = |english: &str| ARDIAS.iter().any(|theirs| english.contains(theirs));
    known
        .into_iter()
        .filter(|(english, _)| !kept(english))
        .flat_map(|(english, chinese)| [english, chinese])
        .chain(MORE.iter().copied())
        .filter_map(|text| Some((text, renamed(text)?)))
        .collect()
});

fn renamed(text: &str) -> Option<String> {
    let new = text
        .replace(ARDIA, OURS)
        .replace("the ardia command", "the savannardia command")
        .replace("run ardia ", "run savannardia ")
        .replace("ardia 命令", "savannardia 命令")
        .replace("运行 ardia ", "运行 savannardia ");
    (new != text).then_some(new)
}

/// What to show for one of Ardia's texts, given its translation.
pub fn ours(english: &str, translated: Option<&'static str>) -> Option<&'static str> {
    let shown = translated.unwrap_or(english);
    if !shown.contains("rdia") {
        return translated;
    }
    NAMES.get(shown).map(String::as_str).or(translated)
}

/// The line on the control pill. Only its own words change: a program's name and title are its own.
pub fn controlling((lead, name, rest): (String, String, String)) -> (String, String, String) {
    const THEIRS: &str = " is controlling Ardia";
    let rest = match rest.strip_prefix(THEIRS) {
        Some(title) => format!(" is controlling {OURS}{title}"),
        None => rest,
    };
    (lead, name, rest)
}

/// Whether a linked program is the browser's command, Ardia's or ours.
pub fn is_command(program: &str) -> bool {
    program == "ardia" || program == OURS
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Locale, t, tr, with_locale};

    #[test]
    fn ardias_own_texts_say_our_name() {
        assert_eq!(t("Quit Ardia"), "Quit savannardia");
        assert_eq!(t("Drive Ardia from your terminal or an agent."), "Drive savannardia from your terminal or an agent.");
        assert_eq!(t("Programs like the ardia command can act in your signed-in pages."), "Programs like the savannardia command can act in your signed-in pages.");
        assert_eq!(tr("Sidebar"), "Sidebar");
        for text in super::MORE {
            assert!(!tr(text).contains(super::ARDIA), "{text}");
        }
    }

    #[test]
    fn other_peoples_words_and_ardias_own_things_are_left() {
        for text in ["Ardia", "Ardia on GitHub", "Couldn't reach Ardia's report server. Check your connection; your draft is kept."] {
            assert_eq!(tr(text), text);
        }
    }

    #[test]
    fn and_so_do_the_translations() {
        with_locale(Locale::SimplifiedChinese, || {
            let shown = t("Drive Ardia from your terminal or an agent.");
            assert!(shown.contains("savannardia") && !shown.contains("Ardia"), "{shown}");
            // Every one that names the command, however it is put, and no address or file name.
            for (english, _) in crate::i18n::entries(Locale::SimplifiedChinese) {
                let left = tr(english).split(|c: char| !c.is_ascii_alphanumeric() && !"./-_@:".contains(c)).any(|word| word == "ardia");
                assert!(!left, "{english}: {}", tr(english));
            }
            assert!(tr("Programs like the ardia command can act in your signed-in pages.").starts_with("savannardia 命令"));
        });
    }

    #[test]
    fn the_control_pill_keeps_what_a_program_calls_itself() {
        let line = |rest: &str| super::controlling((String::new(), "Ardia Tool".into(), rest.into()));
        assert_eq!(line(" is controlling Ardia — Ardia notes"), (String::new(), "Ardia Tool".into(), " is controlling savannardia — Ardia notes".into()));
    }
}
