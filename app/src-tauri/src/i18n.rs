//! The language of the texts the backend writes: validation messages, hints
//! and the error texts of commands. The frontend passes its language with
//! each call; the code that builds a text asks for the current one.
//!
//! The language is kept per thread (`scope`), so the many places that build
//! messages need no extra parameter. Validation runs on one worker thread per
//! run, which makes that safe. A thread that never set one writes English.

use std::cell::Cell;

use serde::Deserialize;

/// Languages the app is translated to; serialized as `"en"` / `"de"`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// The text in this language.
    pub fn pick<'a>(self, en: &'a str, de: &'a str) -> &'a str {
        match self {
            Lang::En => en,
            Lang::De => de,
        }
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) };
}

/// The language of the current thread.
pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

/// Restores the previous language when dropped.
#[must_use = "the language is reset when the guard is dropped"]
pub struct Scope(Lang);

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.0));
    }
}

/// Write texts in `lang` on this thread until the returned guard is dropped.
/// Don't hold the guard across an `.await`: the task may resume on another thread.
pub fn scope(lang: Lang) -> Scope {
    Scope(CURRENT.with(|c| c.replace(lang)))
}

/// A fixed text in the current language.
pub fn t<'a>(en: &'a str, de: &'a str) -> &'a str {
    current().pick(en, de)
}

/// A formatted text in the current language: `tr!("{n} files", "{n} Dateien")`.
/// Both texts are format strings and take the same arguments.
macro_rules! tr {
    ($en:literal, $de:literal $(, $arg:expr)* $(,)?) => {
        match $crate::i18n::current() {
            $crate::i18n::Lang::En => format!($en $(, $arg)*),
            $crate::i18n::Lang::De => format!($de $(, $arg)*),
        }
    };
}
pub(crate) use tr;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_default() {
        assert_eq!(current(), Lang::En);
        assert_eq!(t("file", "Datei"), "file");
    }

    #[test]
    fn a_scope_sets_the_language_and_restores_it() {
        {
            let _german = scope(Lang::De);
            assert_eq!(t("file", "Datei"), "Datei");
            let n = 3;
            assert_eq!(tr!("{n} files", "{n} Dateien"), "3 Dateien");
            {
                let _english = scope(Lang::En);
                assert_eq!(tr!("{} files", "{} Dateien", n), "3 files");
            }
            assert_eq!(current(), Lang::De);
        }
        assert_eq!(current(), Lang::En);
    }

    #[test]
    fn other_threads_keep_their_own_language() {
        let _german = scope(Lang::De);
        let other = std::thread::spawn(current).join().unwrap();
        assert_eq!(other, Lang::En);
    }

    #[test]
    fn deserializes_from_the_frontend_code() {
        assert_eq!(serde_json::from_str::<Lang>("\"de\"").unwrap(), Lang::De);
        assert_eq!(serde_json::from_str::<Lang>("\"en\"").unwrap(), Lang::En);
        assert!(serde_json::from_str::<Lang>("\"fr\"").is_err());
    }
}
