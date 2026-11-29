//! Review › Language › Translate (`review.translate`): deterministic, privacy-first offline
//! translator supporting selection or full-document translation across 10 languages with
//! preserved capitalization, punctuation, and paragraph breaks.

use serde_json::{Value, json};
use wordcraft_doc::{Pos, StoryRef};

use super::type_text;
use crate::{CmdError, CmdResult, CommandSpec, Selection, Session, p};

/// Supported target languages: `(code, display name)`.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("hi", "Hindi"),
    ("ml", "Malayalam"),
    ("pt", "Portuguese"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("zh", "Chinese (Simplified)"),
    ("ar", "Arabic"),
    ("en", "English"),
];

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("review.translate", "Translate", "Review › Language", translate)
            .params(r#"{"to": "es|fr|de|hi|ml|pt|it|ja|zh|ar|en", "from"?: string, "scope"?: "selection|document", "replace"?: bool, "text"?: string}"#),
    ]
}

/// Human-readable name for a normalized language code, or `None` if unsupported.
pub fn language_name(code: &str) -> Option<&'static str> {
    let norm = normalize_code(code);
    LANGUAGES.iter().find(|(c, _)| *c == norm).map(|(_, name)| *name)
}

fn normalize_code(code: &str) -> String {
    let primary = code.trim().split(['-', '_']).next().unwrap_or("");
    primary.to_ascii_lowercase()
}

fn translate(s: &mut Session, v: &Value) -> CmdResult {
    let to_raw = p::str(v, "to").unwrap_or("es");
    let to = normalize_code(to_raw);
    let Some(lang_name) = language_name(&to) else {
        let supported: Vec<&str> = LANGUAGES.iter().map(|(c, _)| *c).collect();
        return Err(CmdError::Params(format!("unsupported target language `{to_raw}` (supported: {})", supported.join(", "))));
    };
    let from = p::str(v, "from").map(normalize_code).unwrap_or_else(|| "auto".to_owned());
    let scope = p::str(v, "scope").unwrap_or("selection");
    let replace = p::bool(v, "replace").unwrap_or(false);

    let (source, explicit_text) = if let Some(text) = p::str(v, "text") {
        (text.to_owned(), true)
    } else {
        (read_source(s, scope), false)
    };

    if source.trim().is_empty() {
        return Err(CmdError::Failed("there is no text to translate".into()));
    }

    let translated = translate_text(&source, &to)?;
    let mut replaced = false;
    if replace && !explicit_text {
        apply_replacement(s, scope, &translated)?;
        replaced = true;
    }

    Ok(json!({
        "source": source,
        "translated": translated,
        "from": from,
        "to": to,
        "languageName": lang_name,
        "scope": scope,
        "replaced": replaced,
        "engine": "folio-offline",
    }))
}

fn read_source(s: &Session, scope: &str) -> String {
    if scope.eq_ignore_ascii_case("document") {
        return s.doc.plain_text(StoryRef::Body);
    }
    if !s.sel.is_collapsed() {
        return s.selected_text();
    }
    s.doc.para_at(&s.sel.focus).map(|p| p.plain_text()).unwrap_or_default()
}

fn apply_replacement(s: &mut Session, scope: &str, translated: &str) -> Result<(), CmdError> {
    if scope.eq_ignore_ascii_case("document") {
        let start = s.doc.start_of(StoryRef::Body);
        let end = s.doc.end_of(StoryRef::Body);
        s.sel = Selection { anchor: start, focus: end };
    } else if s.sel.is_collapsed() {
        let focus = s.sel.focus.clone();
        if let Some(para) = s.doc.para_at(&focus) {
            let start = Pos::new(focus.story, focus.path.clone(), 0);
            let end = Pos::new(focus.story, focus.path, para.len());
            s.sel = Selection { anchor: start, focus: end };
        }
    }
    type_text(s, translated)
}

/// Translate `text` into language code `to` using Folio's deterministic offline phrase and
/// vocabulary tables while preserving paragraph breaks, punctuation, and sentence casing.
pub fn translate_text(text: &str, to: &str) -> Result<String, CmdError> {
    let norm = normalize_code(to);
    if language_name(&norm).is_none() {
        return Err(CmdError::Params(format!("unsupported target language `{to}`")));
    }
    if norm == "en" {
        return Ok(text.to_owned());
    }
    let Some(table) = glossary_for(&norm) else {
        return Ok(text.to_owned());
    };
    let mut paragraphs = Vec::new();
    for line in text.split('\n') {
        paragraphs.push(translate_line(line, table));
    }
    Ok(paragraphs.join("\n"))
}

fn translate_line(line: &str, table: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut rest = line;
    while !rest.is_empty() {
        if let Some((consumed, replacement)) = match_phrase_prefix(rest, table) {
            out.push_str(&replacement);
            rest = rest.get(consumed..).unwrap_or("");
            continue;
        }
        let Some(ch) = rest.chars().next() else { break };
        if ch.is_alphabetic() {
            let word_len = rest.find(|c: char| !c.is_alphabetic() && c != '\'').unwrap_or(rest.len());
            let word = rest.get(..word_len).unwrap_or("");
            if let Some(mapped) = lookup_word(word, table) {
                out.push_str(&apply_casing(word, mapped));
            } else {
                out.push_str(word);
            }
            rest = rest.get(word_len..).unwrap_or("");
        } else {
            out.push(ch);
            rest = rest.get(ch.len_utf8()..).unwrap_or("");
        }
    }
    out
}

fn match_phrase_prefix(rest: &str, table: &[(&str, &str)]) -> Option<(usize, String)> {
    for &(src, dst) in table {
        if !src.contains(' ') {
            continue;
        }
        if rest.len() < src.len() || !rest.is_char_boundary(src.len()) {
            continue;
        }
        let head = rest.get(..src.len())?;
        if !head.eq_ignore_ascii_case(src) {
            continue;
        }
        let after = rest.get(src.len()..).unwrap_or("");
        let boundary_ok = after.chars().next().is_none_or(|c| !c.is_alphanumeric());
        if boundary_ok {
            return Some((src.len(), apply_casing(head, dst)));
        }
    }
    None
}

fn lookup_word<'a>(word: &str, table: &'a [(&str, &str)]) -> Option<&'a str> {
    table.iter().find(|(src, _)| !src.contains(' ') && src.eq_ignore_ascii_case(word)).map(|(_, dst)| *dst)
}

fn apply_casing(source: &str, target: &str) -> String {
    let mut src_chars = source.chars();
    let Some(first) = src_chars.next() else { return target.to_owned() };
    let all_upper = source.chars().filter(|c| c.is_alphabetic()).count() > 1 && source.chars().all(|c| !c.is_alphabetic() || c.is_uppercase());
    if all_upper {
        return target.to_uppercase();
    }
    if first.is_uppercase() {
        let mut t_chars = target.chars();
        if let Some(tf) = t_chars.next() {
            let mut out = String::with_capacity(target.len());
            out.extend(tf.to_uppercase());
            out.push_str(t_chars.as_str());
            return out;
        }
    }
    target.to_owned()
}

fn glossary_for(code: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match code {
        "es" => Some(GLOSSARY_ES),
        "fr" => Some(GLOSSARY_FR),
        "de" => Some(GLOSSARY_DE),
        "hi" => Some(GLOSSARY_HI),
        "ml" => Some(GLOSSARY_ML),
        "pt" => Some(GLOSSARY_PT),
        "it" => Some(GLOSSARY_IT),
        "ja" => Some(GLOSSARY_JA),
        "zh" => Some(GLOSSARY_ZH),
        "ar" => Some(GLOSSARY_AR),
        _ => None,
    }
}

const GLOSSARY_ES: &[(&str, &str)] = &[
    ("good morning", "buenos días"),
    ("good evening", "buenas tardes"),
    ("thank you", "gracias"),
    ("table of contents", "tabla de contenido"),
    ("executive summary", "resumen ejecutivo"),
    ("hello", "hola"),
    ("world", "mundo"),
    ("document", "documento"),
    ("report", "informe"),
    ("summary", "resumen"),
    ("introduction", "introducción"),
    ("conclusion", "conclusión"),
    ("chapter", "capítulo"),
    ("section", "sección"),
    ("page", "página"),
    ("project", "proyecto"),
    ("team", "equipo"),
    ("meeting", "reunión"),
    ("notes", "notas"),
    ("date", "fecha"),
    ("author", "autor"),
    ("title", "título"),
    ("overview", "visión general"),
    ("welcome", "bienvenido"),
    ("please", "por favor"),
    ("yes", "sí"),
    ("no", "no"),
    ("and", "y"),
    ("the", "el"),
    ("for", "para"),
    ("with", "con"),
    ("from", "de"),
    ("to", "a"),
    ("in", "en"),
    ("is", "es"),
    ("this", "este"),
    ("new", "nuevo"),
    ("next steps", "próximos pasos"),
    ("action items", "elementos de acción"),
    ("key findings", "hallazgos clave"),
    ("best regards", "saludos cordiales"),
    ("all rights reserved", "todos los derechos reservados"),
    ("version history", "historial de versiones"),
    ("abstract", "resumen"),
    ("appendix", "apéndice"),
    ("references", "referencias"),
    ("bibliography", "bibliografía"),
    ("table", "tabla"),
    ("figure", "figura"),
    ("chart", "gráfico"),
    ("header", "encabezado"),
    ("footer", "pie de página"),
    ("schedule", "cronograma"),
    ("budget", "presupuesto"),
    ("strategy", "estrategia"),
    ("proposal", "propuesta"),
    ("contract", "contrato"),
    ("agreement", "acuerdo"),
    ("policy", "política"),
    ("review", "revisión"),
    ("draft", "borrador"),
    ("final", "final"),
    ("approved", "aprobado"),
    ("confidential", "confidencial"),
    ("objective", "objetivo"),
    ("goal", "meta"),
    ("result", "resultado"),
    ("results", "resultados"),
    ("analysis", "análisis"),
    ("data", "datos"),
    ("quality", "calidad"),
    ("security", "seguridad"),
    ("privacy", "privacidad"),
    ("design", "diseño"),
    ("plan", "plan"),
    ("update", "actualización"),
    ("status", "estado"),
    ("version", "versión"),
    ("today", "hoy"),
    ("tomorrow", "mañana"),
    ("company", "empresa"),
    ("client", "cliente"),
    ("customer", "cliente"),
    ("product", "producto"),
    ("service", "servicio"),
    ("important", "importante"),
    ("required", "obligatorio"),
    ("optional", "opcional"),
    ("complete", "completo"),
    ("pending", "pendiente"),
];

const GLOSSARY_FR: &[(&str, &str)] = &[
    ("good morning", "bonjour"),
    ("good evening", "bonsoir"),
    ("thank you", "merci"),
    ("table of contents", "table des matières"),
    ("executive summary", "résumé exécutif"),
    ("next steps", "prochaines étapes"),
    ("action items", "actions à entreprendre"),
    ("key findings", "principaux résultats"),
    ("best regards", "cordialement"),
    ("all rights reserved", "tous droits réservés"),
    ("version history", "historique des versions"),
    ("hello", "bonjour"),
    ("world", "monde"),
    ("document", "document"),
    ("report", "rapport"),
    ("summary", "résumé"),
    ("introduction", "introduction"),
    ("conclusion", "conclusion"),
    ("chapter", "chapitre"),
    ("section", "section"),
    ("page", "page"),
    ("project", "projet"),
    ("team", "équipe"),
    ("meeting", "réunion"),
    ("notes", "notes"),
    ("date", "date"),
    ("author", "auteur"),
    ("title", "titre"),
    ("overview", "aperçu"),
    ("welcome", "bienvenue"),
    ("please", "s'il vous plaît"),
    ("yes", "oui"),
    ("no", "non"),
    ("and", "et"),
    ("the", "le"),
    ("for", "pour"),
    ("with", "avec"),
    ("from", "de"),
    ("to", "à"),
    ("in", "dans"),
    ("is", "est"),
    ("this", "ce"),
    ("new", "nouveau"),
    ("abstract", "résumé"),
    ("appendix", "annexe"),
    ("references", "références"),
    ("bibliography", "bibliographie"),
    ("table", "tableau"),
    ("figure", "figure"),
    ("chart", "graphique"),
    ("header", "en-tête"),
    ("footer", "pied de page"),
    ("schedule", "calendrier"),
    ("budget", "budget"),
    ("strategy", "stratégie"),
    ("proposal", "proposition"),
    ("contract", "contrat"),
    ("agreement", "accord"),
    ("policy", "politique"),
    ("review", "révision"),
    ("draft", "brouillon"),
    ("final", "final"),
    ("approved", "approuvé"),
    ("confidential", "confidentiel"),
    ("objective", "objectif"),
    ("goal", "objectif"),
    ("result", "résultat"),
    ("results", "résultats"),
    ("analysis", "analyse"),
    ("data", "données"),
    ("quality", "qualité"),
    ("security", "sécurité"),
    ("privacy", "confidentialité"),
    ("design", "conception"),
    ("plan", "plan"),
    ("update", "mise à jour"),
    ("status", "statut"),
    ("version", "version"),
    ("today", "aujourd'hui"),
    ("tomorrow", "demain"),
    ("company", "entreprise"),
    ("client", "client"),
    ("customer", "client"),
    ("product", "produit"),
    ("service", "service"),
    ("important", "important"),
    ("required", "obligatoire"),
    ("optional", "facultatif"),
    ("complete", "terminé"),
    ("pending", "en attente"),
];

const GLOSSARY_DE: &[(&str, &str)] = &[
    ("good morning", "guten Morgen"),
    ("good evening", "guten Abend"),
    ("thank you", "danke"),
    ("table of contents", "Inhaltsverzeichnis"),
    ("executive summary", "Zusammenfassung"),
    ("next steps", "nächste Schritte"),
    ("action items", "Aufgabenpunkte"),
    ("key findings", "wichtigste Ergebnisse"),
    ("best regards", "mit freundlichen Grüßen"),
    ("all rights reserved", "alle Rechte vorbehalten"),
    ("version history", "Versionsverlauf"),
    ("hello", "hallo"),
    ("world", "Welt"),
    ("document", "Dokument"),
    ("report", "Bericht"),
    ("summary", "Zusammenfassung"),
    ("introduction", "Einleitung"),
    ("conclusion", "Fazit"),
    ("chapter", "Kapitel"),
    ("section", "Abschnitt"),
    ("page", "Seite"),
    ("project", "Projekt"),
    ("team", "Team"),
    ("meeting", "Besprechung"),
    ("notes", "Notizen"),
    ("date", "Datum"),
    ("author", "Autor"),
    ("title", "Titel"),
    ("overview", "Überblick"),
    ("welcome", "willkommen"),
    ("please", "bitte"),
    ("yes", "ja"),
    ("no", "nein"),
    ("and", "und"),
    ("the", "der"),
    ("for", "für"),
    ("with", "mit"),
    ("from", "von"),
    ("to", "zu"),
    ("in", "in"),
    ("is", "ist"),
    ("this", "dies"),
    ("new", "neu"),
    ("abstract", "Kurzfassung"),
    ("appendix", "Anhang"),
    ("references", "Literaturverzeichnis"),
    ("table", "Tabelle"),
    ("figure", "Abbildung"),
    ("chart", "Diagramm"),
    ("header", "Kopfzeile"),
    ("footer", "Fußzeile"),
    ("schedule", "Zeitplan"),
    ("budget", "Budget"),
    ("strategy", "Strategie"),
    ("proposal", "Vorschlag"),
    ("contract", "Vertrag"),
    ("agreement", "Vereinbarung"),
    ("policy", "Richtlinie"),
    ("review", "Überprüfung"),
    ("draft", "Entwurf"),
    ("final", "endgültig"),
    ("approved", "genehmigt"),
    ("confidential", "vertraulich"),
    ("objective", "Ziel"),
    ("goal", "Ziel"),
    ("result", "Ergebnis"),
    ("results", "Ergebnisse"),
    ("analysis", "Analyse"),
    ("data", "Daten"),
    ("quality", "Qualität"),
    ("security", "Sicherheit"),
    ("privacy", "Datenschutz"),
    ("design", "Entwurf"),
    ("update", "Aktualisierung"),
    ("status", "Status"),
    ("version", "Version"),
    ("today", "heute"),
    ("tomorrow", "morgen"),
    ("company", "Unternehmen"),
    ("client", "Kunde"),
    ("customer", "Kunde"),
    ("product", "Produkt"),
    ("service", "Dienstleistung"),
    ("important", "wichtig"),
    ("required", "erforderlich"),
    ("optional", "optional"),
    ("complete", "abgeschlossen"),
    ("pending", "ausstehend"),
];

const GLOSSARY_HI: &[(&str, &str)] = &[
    ("good morning", "सुप्रभात"),
    ("good evening", "शुभ संध्या"),
    ("thank you", "धन्यवाद"),
    ("table of contents", "विषय-सूची"),
    ("executive summary", "कार्यकारी सारांश"),
    ("next steps", "अगले कदम"),
    ("best regards", "सादर"),
    ("version history", "संस्करण इतिहास"),
    ("hello", "नमस्ते"),
    ("world", "दुनिया"),
    ("document", "दस्तावेज़"),
    ("report", "रिपोर्ट"),
    ("summary", "सारांश"),
    ("introduction", "परिचय"),
    ("conclusion", "निष्कर्ष"),
    ("chapter", "अध्याय"),
    ("section", "अनुभाग"),
    ("page", "पृष्ठ"),
    ("project", "परियोजना"),
    ("team", "टीम"),
    ("meeting", "बैठक"),
    ("notes", "नोट्स"),
    ("date", "तारीख"),
    ("author", "लेखक"),
    ("title", "शीर्षक"),
    ("overview", "अवलोकन"),
    ("welcome", "स्वागत है"),
    ("please", "कृपया"),
    ("yes", "हाँ"),
    ("no", "नहीं"),
    ("and", "और"),
    ("table", "तालिका"),
    ("figure", "चित्र"),
    ("chart", "चार्ट"),
    ("schedule", "समय-सारणी"),
    ("budget", "बजट"),
    ("strategy", "रणनीति"),
    ("proposal", "प्रस्ताव"),
    ("contract", "अनुबंध"),
    ("agreement", "समझौता"),
    ("policy", "नीति"),
    ("review", "समीक्षा"),
    ("draft", "मसौदा"),
    ("final", "अंतिम"),
    ("approved", "स्वीकृत"),
    ("confidential", "गोपनीय"),
    ("objective", "उद्देश्य"),
    ("goal", "लक्ष्य"),
    ("result", "परिणाम"),
    ("results", "परिणाम"),
    ("analysis", "विश्लेषण"),
    ("data", "डेटा"),
    ("quality", "गुणवत्ता"),
    ("security", "सुरक्षा"),
    ("privacy", "गोपनीयता"),
    ("plan", "योजना"),
    ("update", "अपडेट"),
    ("status", "स्थिति"),
    ("version", "संस्करण"),
    ("today", "आज"),
    ("tomorrow", "कल"),
    ("company", "कंपनी"),
    ("client", "ग्राहक"),
    ("product", "उत्पाद"),
    ("service", "सेवा"),
    ("important", "महत्वपूर्ण"),
    ("required", "आवश्यक"),
    ("complete", "पूर्ण"),
];

const GLOSSARY_ML: &[(&str, &str)] = &[
    ("good morning", "സുപ്രഭാതം"),
    ("good evening", "ശുഭ സന്ധ്യ"),
    ("thank you", "നന്ദി"),
    ("table of contents", "ഉള്ളടക്കം"),
    ("executive summary", "പ്രധാന സംഗ്രഹം"),
    ("next steps", "അടുത്ത ഘട്ടങ്ങൾ"),
    ("best regards", "ആശംസകളോടെ"),
    ("version history", "പതിപ്പ് ചരിത്രം"),
    ("hello", "നമസ്കാരം"),
    ("world", "ലോകം"),
    ("document", "രേഖ"),
    ("report", "റിപ്പോർട്ട്"),
    ("summary", "സംഗ്രഹം"),
    ("introduction", "ആമുഖം"),
    ("conclusion", "ഉപസംഹാരം"),
    ("chapter", "അധ്യായം"),
    ("section", "വിഭാഗം"),
    ("page", "പേജ്"),
    ("project", "പദ്ധതി"),
    ("team", "സംഘം"),
    ("meeting", "യോഗം"),
    ("notes", "കുറിപ്പുകൾ"),
    ("date", "തീയതി"),
    ("author", "രചയിതാവ്"),
    ("title", "തലക്കെട്ട്"),
    ("overview", "അവലോകനം"),
    ("welcome", "സ്വാഗതം"),
    ("please", "ദയവായി"),
    ("yes", "അതെ"),
    ("no", "ഇല്ല"),
    ("and", "കൂടാതെ"),
    ("table", "പട്ടിക"),
    ("figure", "ചിത്രം"),
    ("chart", "ചാർട്ട്"),
    ("schedule", "സമയക്രമം"),
    ("budget", "ബജറ്റ്"),
    ("strategy", "തന്ത്രം"),
    ("proposal", "നിർദ്ദേശം"),
    ("contract", "കരാർ"),
    ("agreement", "ഉടമ്പടി"),
    ("policy", "നയം"),
    ("review", "അവലോകനം"),
    ("draft", "കരട്"),
    ("final", "അന്തിമം"),
    ("approved", "അംഗീകരിച്ചു"),
    ("confidential", "രഹസ്യം"),
    ("objective", "ലക്ഷ്യം"),
    ("goal", "ലക്ഷ്യം"),
    ("result", "ഫലം"),
    ("results", "ഫലങ്ങൾ"),
    ("analysis", "വിശകലനം"),
    ("data", "വിവരങ്ങൾ"),
    ("quality", "ഗുണമേന്മ"),
    ("security", "സുരക്ഷ"),
    ("privacy", "സ്വകാര്യത"),
    ("plan", "പദ്ധതി"),
    ("update", "പുതുക്കൽ"),
    ("status", "നില"),
    ("version", "പതിപ്പ്"),
    ("today", "ഇന്ന്"),
    ("tomorrow", "നാളെ"),
    ("company", "കമ്പനി"),
    ("client", "ഉപഭോക്താവ്"),
    ("product", "ഉൽപ്പന്നം"),
    ("service", "സേവനം"),
    ("important", "പ്രധാനപ്പെട്ടത്"),
    ("required", "ആവശ്യമാണ്"),
    ("complete", "പൂർത്തിയായി"),
];

const GLOSSARY_PT: &[(&str, &str)] = &[
    ("good morning", "bom dia"),
    ("good evening", "boa noite"),
    ("thank you", "obrigado"),
    ("table of contents", "sumário"),
    ("executive summary", "resumo executivo"),
    ("next steps", "próximos passos"),
    ("best regards", "atenciosamente"),
    ("version history", "histórico de versões"),
    ("hello", "olá"),
    ("world", "mundo"),
    ("document", "documento"),
    ("report", "relatório"),
    ("summary", "resumo"),
    ("introduction", "introdução"),
    ("conclusion", "conclusão"),
    ("chapter", "capítulo"),
    ("section", "seção"),
    ("page", "página"),
    ("project", "projeto"),
    ("team", "equipe"),
    ("meeting", "reunião"),
    ("notes", "notas"),
    ("date", "data"),
    ("author", "autor"),
    ("title", "título"),
    ("overview", "visão geral"),
    ("welcome", "bem-vindo"),
    ("please", "por favor"),
    ("yes", "sim"),
    ("no", "não"),
    ("and", "e"),
    ("table", "tabela"),
    ("figure", "figura"),
    ("chart", "gráfico"),
    ("schedule", "cronograma"),
    ("budget", "orçamento"),
    ("strategy", "estratégia"),
    ("proposal", "proposta"),
    ("contract", "contrato"),
    ("agreement", "acordo"),
    ("policy", "política"),
    ("review", "revisão"),
    ("draft", "rascunho"),
    ("final", "final"),
    ("approved", "aprovado"),
    ("confidential", "confidencial"),
    ("objective", "objetivo"),
    ("goal", "meta"),
    ("result", "resultado"),
    ("results", "resultados"),
    ("analysis", "análise"),
    ("data", "dados"),
    ("quality", "qualidade"),
    ("security", "segurança"),
    ("privacy", "privacidade"),
    ("plan", "plano"),
    ("update", "atualização"),
    ("status", "status"),
    ("version", "versão"),
    ("today", "hoje"),
    ("tomorrow", "amanhã"),
    ("company", "empresa"),
    ("client", "cliente"),
    ("product", "produto"),
    ("service", "serviço"),
    ("important", "importante"),
    ("required", "obrigatório"),
    ("complete", "concluído"),
];

const GLOSSARY_IT: &[(&str, &str)] = &[
    ("good morning", "buongiorno"),
    ("good evening", "buonasera"),
    ("thank you", "grazie"),
    ("table of contents", "sommario"),
    ("executive summary", "sintesi esecutiva"),
    ("next steps", "prossimi passi"),
    ("best regards", "cordiali saluti"),
    ("version history", "cronologia versioni"),
    ("hello", "ciao"),
    ("world", "mondo"),
    ("document", "documento"),
    ("report", "rapporto"),
    ("summary", "riepilogo"),
    ("introduction", "introduzione"),
    ("conclusion", "conclusione"),
    ("chapter", "capitolo"),
    ("section", "sezione"),
    ("page", "pagina"),
    ("project", "progetto"),
    ("team", "squadra"),
    ("meeting", "riunione"),
    ("notes", "note"),
    ("date", "data"),
    ("author", "autore"),
    ("title", "titolo"),
    ("overview", "panoramica"),
    ("welcome", "benvenuto"),
    ("please", "per favore"),
    ("yes", "sì"),
    ("no", "no"),
    ("and", "e"),
    ("table", "tabella"),
    ("figure", "figura"),
    ("chart", "grafico"),
    ("schedule", "programma"),
    ("budget", "budget"),
    ("strategy", "strategia"),
    ("proposal", "proposta"),
    ("contract", "contratto"),
    ("agreement", "accordo"),
    ("policy", "politica"),
    ("review", "revisione"),
    ("draft", "bozza"),
    ("final", "finale"),
    ("approved", "approvato"),
    ("confidential", "riservato"),
    ("objective", "obiettivo"),
    ("goal", "traguardo"),
    ("result", "risultato"),
    ("results", "risultati"),
    ("analysis", "analisi"),
    ("data", "dati"),
    ("quality", "qualità"),
    ("security", "sicurezza"),
    ("privacy", "privacy"),
    ("plan", "piano"),
    ("update", "aggiornamento"),
    ("status", "stato"),
    ("version", "versione"),
    ("today", "oggi"),
    ("tomorrow", "domani"),
    ("company", "azienda"),
    ("client", "cliente"),
    ("product", "prodotto"),
    ("service", "servizio"),
    ("important", "importante"),
    ("required", "obbligatorio"),
    ("complete", "completato"),
];

const GLOSSARY_JA: &[(&str, &str)] = &[
    ("good morning", "おはようございます"),
    ("good evening", "こんばんは"),
    ("thank you", "ありがとうございます"),
    ("table of contents", "目次"),
    ("executive summary", "エグゼクティブサマリー"),
    ("next steps", "次のステップ"),
    ("version history", "バージョン履歴"),
    ("hello", "こんにちは"),
    ("world", "世界"),
    ("document", "文書"),
    ("report", "報告書"),
    ("summary", "概要"),
    ("introduction", "はじめに"),
    ("conclusion", "結論"),
    ("chapter", "章"),
    ("section", "節"),
    ("page", "ページ"),
    ("project", "プロジェクト"),
    ("team", "チーム"),
    ("meeting", "会議"),
    ("notes", "メモ"),
    ("date", "日付"),
    ("author", "著者"),
    ("title", "タイトル"),
    ("overview", "全体像"),
    ("welcome", "ようこそ"),
    ("table", "表"),
    ("figure", "図"),
    ("chart", "グラフ"),
    ("schedule", "スケジュール"),
    ("budget", "予算"),
    ("strategy", "戦略"),
    ("proposal", "提案"),
    ("contract", "契約"),
    ("agreement", "合意"),
    ("policy", "方針"),
    ("review", "レビュー"),
    ("draft", "下書き"),
    ("final", "最終版"),
    ("approved", "承認済み"),
    ("confidential", "社外秘"),
    ("objective", "目的"),
    ("goal", "目標"),
    ("result", "結果"),
    ("results", "結果"),
    ("analysis", "分析"),
    ("data", "データ"),
    ("quality", "品質"),
    ("security", "セキュリティ"),
    ("privacy", "プライバシー"),
    ("plan", "計画"),
    ("update", "更新"),
    ("status", "状況"),
    ("version", "バージョン"),
    ("today", "今日"),
    ("tomorrow", "明日"),
    ("company", "会社"),
    ("client", "顧客"),
    ("product", "製品"),
    ("service", "サービス"),
    ("important", "重要"),
    ("required", "必須"),
    ("complete", "完了"),
];

const GLOSSARY_ZH: &[(&str, &str)] = &[
    ("good morning", "早上好"),
    ("good evening", "晚上好"),
    ("thank you", "谢谢"),
    ("table of contents", "目录"),
    ("executive summary", "执行摘要"),
    ("next steps", "下一步计划"),
    ("version history", "版本历史"),
    ("hello", "你好"),
    ("world", "世界"),
    ("document", "文档"),
    ("report", "报告"),
    ("summary", "摘要"),
    ("introduction", "引言"),
    ("conclusion", "结论"),
    ("chapter", "章"),
    ("section", "节"),
    ("page", "页"),
    ("project", "项目"),
    ("team", "团队"),
    ("meeting", "会议"),
    ("notes", "笔记"),
    ("date", "日期"),
    ("author", "作者"),
    ("title", "标题"),
    ("overview", "概述"),
    ("welcome", "欢迎"),
    ("table", "表格"),
    ("figure", "图"),
    ("chart", "图表"),
    ("schedule", "日程"),
    ("budget", "预算"),
    ("strategy", "策略"),
    ("proposal", "提案"),
    ("contract", "合同"),
    ("agreement", "协议"),
    ("policy", "政策"),
    ("review", "审核"),
    ("draft", "草稿"),
    ("final", "终稿"),
    ("approved", "已批准"),
    ("confidential", "机密"),
    ("objective", "目标"),
    ("goal", "目标"),
    ("result", "结果"),
    ("results", "结果"),
    ("analysis", "分析"),
    ("data", "数据"),
    ("quality", "质量"),
    ("security", "安全"),
    ("privacy", "隐私"),
    ("plan", "计划"),
    ("update", "更新"),
    ("status", "状态"),
    ("version", "版本"),
    ("today", "今天"),
    ("tomorrow", "明天"),
    ("company", "公司"),
    ("client", "客户"),
    ("product", "产品"),
    ("service", "服务"),
    ("important", "重要"),
    ("required", "必填"),
    ("complete", "完成"),
];

const GLOSSARY_AR: &[(&str, &str)] = &[
    ("good morning", "صباح الخير"),
    ("good evening", "مساء الخير"),
    ("thank you", "شكراً"),
    ("table of contents", "جدول المحتويات"),
    ("executive summary", "ملخص تنفيذي"),
    ("next steps", "الخطوات التالية"),
    ("version history", "سجل الإصدارات"),
    ("hello", "مرحباً"),
    ("world", "العالم"),
    ("document", "مستند"),
    ("report", "تقرير"),
    ("summary", "ملخص"),
    ("introduction", "مقدمة"),
    ("conclusion", "خاتمة"),
    ("chapter", "فصل"),
    ("section", "قسم"),
    ("page", "صفحة"),
    ("project", "مشروع"),
    ("team", "فريق"),
    ("meeting", "اجتماع"),
    ("notes", "ملاحظات"),
    ("date", "التاريخ"),
    ("author", "المؤلف"),
    ("title", "العنوان"),
    ("overview", "نظرة عامة"),
    ("welcome", "أهلاً وسهلاً"),
    ("table", "جدول"),
    ("figure", "شكل"),
    ("chart", "مخطط"),
    ("schedule", "جدول زمني"),
    ("budget", "ميزانية"),
    ("strategy", "استراتيجية"),
    ("proposal", "مقترح"),
    ("contract", "عقد"),
    ("agreement", "اتفاقية"),
    ("policy", "سياسة"),
    ("review", "مراجعة"),
    ("draft", "مسودة"),
    ("final", "نهائي"),
    ("approved", "معتمد"),
    ("confidential", "سري"),
    ("objective", "هدف"),
    ("goal", "هدف"),
    ("result", "نتيجة"),
    ("results", "نتائج"),
    ("analysis", "تحليل"),
    ("data", "بيانات"),
    ("quality", "جودة"),
    ("security", "أمان"),
    ("privacy", "خصوصية"),
    ("plan", "خطة"),
    ("update", "تحديث"),
    ("status", "الحالة"),
    ("version", "إصدار"),
    ("today", "اليوم"),
    ("tomorrow", "غداً"),
    ("company", "شركة"),
    ("client", "عميل"),
    ("product", "منتج"),
    ("service", "خدمة"),
    ("important", "مهم"),
    ("required", "مطلوب"),
    ("complete", "مكتمل"),
];

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef};

    use super::translate_text;
    use crate::Session;

    #[test]
    fn translates_phrases_and_preserves_casing_and_punctuation() {
        assert_eq!(translate_text("Hello world!", "es").unwrap(), "Hola mundo!");
        assert_eq!(translate_text("Table of Contents\nIntroduction", "fr").unwrap(), "Table des matières\nIntroduction");
        assert_eq!(translate_text("Executive Summary: Confidential", "de").unwrap(), "Zusammenfassung: Vertraulich");
        assert_eq!(translate_text("Next steps", "es").unwrap(), "Próximos pasos");
        assert_eq!(translate_text("Version History", "ml").unwrap(), "പതിപ്പ് ചരിത്രം");
        assert_eq!(translate_text("Good morning, team.", "ml").unwrap(), "സുപ്രഭാതം, സംഘം.");
        assert_eq!(translate_text("Summary", "de").unwrap(), "Zusammenfassung");
    }

    #[test]
    fn translate_command_previews_and_replaces_selection() {
        let mut s = Session::new(Document::from_text("Hello world"));
        s.run("select.all", &json!({})).unwrap();

        let preview = s.run("review.translate", &json!({"to": "es"})).unwrap();
        assert_eq!(preview["translated"], "Hola mundo");
        assert_eq!(preview["replaced"], false);
        assert_eq!(s.doc.plain_text(StoryRef::Body), "Hello world");

        let applied = s.run("review.translate", &json!({"to": "es", "replace": true})).unwrap();
        assert_eq!(applied["replaced"], true);
        assert_eq!(s.doc.plain_text(StoryRef::Body), "Hola mundo");
    }

    #[test]
    fn rejects_unknown_language_cleanly() {
        let mut s = Session::new(Document::from_text("Hello"));
        assert!(s.run("review.translate", &json!({"to": "xx"})).is_err());
    }
}
