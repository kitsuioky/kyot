pub struct SetupText {
    pub title: &'static str,
    pub question: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub hint: &'static str,
}

pub fn system_language() -> String {
    // LC_ALL overrides the message category; LANGUAGE supplies a preference list.
    let all = std::env::var("LC_ALL").unwrap_or_default();
    let messages = std::env::var("LC_MESSAGES").unwrap_or_default();
    let lang = std::env::var("LANG").unwrap_or_default();
    let base = [&all, &messages, &lang].into_iter()
        .find(|s| !s.is_empty()).map(String::as_str).unwrap_or("C");
    if base == "C" || base == "POSIX" || base.starts_with("C.") {
        return "en".into();
    }
    let preferences = std::env::var("LANGUAGE").unwrap_or_default();
    language_code(if preferences.is_empty() { base } else { &preferences })
}

fn language_code(locale: &str) -> String {
    locale.split([':', '_', '-', '.', '@']).next().unwrap_or("en").to_ascii_lowercase()
}

pub fn setup_text(language: &str) -> SetupText {
    let (title, question, yes, no, hint) = match language {
        "pt" => ("Terminal padrão", "Usar Kyot como terminal padrão?",
            "Sim (Yes)", "Não (No)", "↑↓ / Tab: escolher · Enter: confirmar · Esc: Não"),
        "es" => ("Terminal predeterminada", "¿Usar Kyot como terminal predeterminada?",
            "Sí (Yes)", "No", "↑↓ / Tab: elegir · Enter: confirmar · Esc: No"),
        "fr" => ("Terminal par défaut", "Utiliser Kyot comme terminal par défaut ?",
            "Oui (Yes)", "Non (No)", "↑↓ / Tab : choisir · Entrée : valider · Échap : Non"),
        "de" => ("Standardterminal", "Kyot als Standardterminal verwenden?",
            "Ja (Yes)", "Nein (No)", "↑↓ / Tab: wählen · Enter: bestätigen · Esc: Nein"),
        "it" => ("Terminale predefinito", "Usare Kyot come terminale predefinito?",
            "Sì (Yes)", "No", "↑↓ / Tab: scegli · Invio: conferma · Esc: No"),
        "ru" => ("Терминал по умолчанию", "Сделать Kyot терминалом по умолчанию?",
            "Да (Yes)", "Нет (No)", "↑↓ / Tab: выбор · Enter: принять · Esc: Нет"),
        _ => ("Default terminal", "Use Kyot as your default terminal?",
            "Yes", "No", "↑↓ / Tab: choose · Enter: confirm · Esc: No"),
    };
    SetupText { title, question, yes, no, hint }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_variants_and_fallback() {
        assert_eq!(language_code("pt_BR.UTF-8"), "pt");
        assert_eq!(language_code("de-DE:en"), "de");
        assert_eq!(setup_text("unknown").yes, "Yes");
        for language in ["en", "pt", "es", "fr", "de", "it", "ru"] {
            let text = setup_text(language);
            assert!(!text.question.is_empty());
            assert!(text.hint.chars().count() <= 62);
        }
    }
}
