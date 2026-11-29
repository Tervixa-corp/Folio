//! Offline English thesaurus clusters: bidirectional synonyms and antonyms with basic stem fallback.

/// Each entry is `(synonyms, antonyms)` for a closely related concept cluster.
/// Looking up any word in `synonyms` returns every other member as a synonym and `antonyms` as antonyms.
const CLUSTERS: &[(&[&str], &[&str])] = &[
    (&["good", "fine", "excellent", "decent", "solid", "worthy", "admirable", "quality"], &["bad", "poor", "inferior"]),
    (&["bad", "poor", "inferior", "faulty", "unpleasant", "flawed", "substandard"], &["good", "excellent", "fine"]),
    (&["big", "large", "huge", "sizable", "vast", "major", "enormous", "immense"], &["small", "tiny", "minor"]),
    (&["small", "little", "tiny", "compact", "minor", "modest", "petite", "miniature"], &["big", "large", "huge"]),
    (&["fast", "quick", "rapid", "swift", "speedy", "brisk", "prompt", "nimble"], &["slow", "sluggish", "gradual"]),
    (&["slow", "unhurried", "gradual", "leisurely", "sluggish", "deliberate", "delayed"], &["fast", "quick", "rapid"]),
    (&["happy", "glad", "cheerful", "content", "joyful", "pleased", "delighted", "upbeat"], &["sad", "unhappy", "gloomy"]),
    (&["sad", "unhappy", "sorrowful", "downcast", "gloomy", "melancholy", "dejected"], &["happy", "joyful", "cheerful"]),
    (&["important", "significant", "key", "vital", "essential", "critical", "crucial", "notable"], &["trivial", "minor", "unimportant"]),
    (&["show", "display", "reveal", "present", "demonstrate", "exhibit", "illustrate"], &["hide", "conceal", "obscure"]),
    (&["hide", "conceal", "cover", "obscure", "mask", "veil", "withhold"], &["show", "reveal", "expose"]),
    (&["make", "create", "build", "produce", "craft", "form", "construct", "generate"], &["destroy", "demolish", "ruin"]),
    (&["destroy", "demolish", "ruin", "wreck", "dismantle", "eliminate", "shatter"], &["make", "create", "build"]),
    (&["use", "employ", "apply", "utilize", "operate", "leverage", "exercise"], &["neglect", "discard", "ignore"]),
    (&["help", "assist", "aid", "support", "serve", "facilitate", "back"], &["hinder", "obstruct", "block"]),
    (&["start", "begin", "launch", "open", "initiate", "commence", "embark"], &["end", "finish", "stop"]),
    (&["end", "finish", "close", "conclude", "stop", "complete", "terminate"], &["start", "begin", "open"]),
    (&["say", "state", "tell", "remark", "mention", "declare", "express", "announce"], &["withhold", "suppress"]),
    (&["think", "believe", "consider", "reckon", "suppose", "reflect", "ponder", "assume"], &["ignore", "disregard"]),
    (&["new", "fresh", "novel", "recent", "modern", "latest", "contemporary", "original"], &["old", "ancient", "outdated"]),
    (&["old", "aged", "former", "ancient", "vintage", "antique", "dated", "obsolete"], &["new", "modern", "fresh"]),
    (&["beautiful", "lovely", "attractive", "gorgeous", "stunning", "elegant", "graceful"], &["ugly", "plain", "unattractive"]),
    (&["easy", "simple", "effortless", "straightforward", "uncomplicated", "smooth"], &["hard", "difficult", "complex"]),
    (&["hard", "difficult", "tough", "demanding", "challenging", "arduous", "rigorous"], &["easy", "simple", "effortless"]),
    (&["work", "labor", "effort", "job", "task", "operate", "function", "endeavor"], &["rest", "leisure", "idle"]),
    (&["idea", "concept", "notion", "thought", "plan", "proposal", "insight", "vision"], &["reality", "fact"]),
    (&["change", "alter", "modify", "adjust", "shift", "transform", "revise", "adapt"], &["preserve", "maintain", "keep"]),
    (&["great", "excellent", "superb", "terrific", "considerable", "outstanding", "remarkable"], &["mediocre", "ordinary", "poor"]),
    (&["very", "extremely", "highly", "truly", "really", "remarkably", "exceptionally"], &["barely", "slightly", "hardly"]),
    (&["shared", "common", "joint", "communal", "mutual", "collective", "public"], &["private", "personal", "exclusive"]),
    (&["community", "group", "society", "collective", "circle", "network", "association"], &["individual", "solitude"]),
    (&["clear", "plain", "obvious", "evident", "transparent", "lucid", "distinct", "crisp"], &["unclear", "vague", "ambiguous"]),
    (&["vague", "unclear", "ambiguous", "fuzzy", "obscure", "indistinct", "imprecise"], &["clear", "explicit", "precise"]),
    (&["strong", "powerful", "sturdy", "robust", "firm", "resilient", "potent", "solid"], &["weak", "fragile", "feeble"]),
    (&["weak", "fragile", "feeble", "frail", "delicate", "vulnerable", "faint"], &["strong", "robust", "powerful"]),
    (&["true", "accurate", "correct", "factual", "valid", "genuine", "authentic", "exact"], &["false", "wrong", "inaccurate"]),
    (&["false", "wrong", "inaccurate", "untrue", "mistaken", "erroneous", "invalid"], &["true", "accurate", "correct"]),
    (&["right", "proper", "suitable", "fitting", "appropriate", "correct", "fair"], &["wrong", "improper", "unfair"]),
    (&["smart", "clever", "intelligent", "bright", "sharp", "astute", "brilliant", "wise"], &["foolish", "unwise", "dull"]),
    (&["brave", "bold", "courageous", "fearless", "daring", "valiant", "confident"], &["timid", "fearful", "cowardly"]),
    (&["calm", "peaceful", "quiet", "serene", "tranquil", "composed", "steady", "gentle"], &["anxious", "agitated", "chaotic"]),
    (&["angry", "furious", "irate", "upset", "annoyed", "indignant", "frustrated"], &["calm", "pleased", "content"]),
    (&["afraid", "scared", "fearful", "anxious", "nervous", "worried", "uneasy"], &["brave", "confident", "calm"]),
    (&["bright", "brilliant", "luminous", "radiant", "vivid", "shiny", "glowing"], &["dark", "dim", "dull"]),
    (&["dark", "dim", "shadowy", "murky", "gloomy", "obscure", "bleak"], &["bright", "light", "luminous"]),
    (&["clean", "neat", "tidy", "spotless", "pure", "fresh", "orderly", "crisp"], &["dirty", "messy", "cluttered"]),
    (&["dirty", "messy", "filthy", "stained", "untidy", "cluttered", "muddy"], &["clean", "neat", "spotless"]),
    (&["cold", "chilly", "cool", "freezing", "icy", "frigid", "crisp"], &["hot", "warm", "boiling"]),
    (&["hot", "warm", "heated", "fiery", "scorching", "toasty", "sweltering"], &["cold", "chilly", "cool"]),
    (&["rich", "wealthy", "affluent", "prosperous", "abundant", "plentiful", "lavish"], &["poor", "scarce", "impoverished"]),
    (&["safe", "secure", "protected", "harmless", "reliable", "guarded", "sound"], &["dangerous", "risky", "unsafe"]),
    (&["dangerous", "risky", "hazardous", "perilous", "unsafe", "treacherous"], &["safe", "secure", "harmless"]),
    (&["short", "brief", "concise", "terse", "compact", "succinct", "abbreviated"], &["long", "lengthy", "extended"]),
    (&["long", "lengthy", "extended", "prolonged", "extensive", "enduring", "drawn-out"], &["short", "brief", "concise"]),
    (&["high", "tall", "elevated", "lofty", "towering", "steep", "soaring"], &["low", "short", "shallow"]),
    (&["low", "short", "shallow", "modest", "reduced", "minimal", "humble"], &["high", "tall", "elevated"]),
    (&["wide", "broad", "expansive", "spacious", "extensive", "sweeping", "roomy"], &["narrow", "tight", "cramped"]),
    (&["narrow", "slim", "slender", "tight", "confined", "restricted", "thin"], &["wide", "broad", "spacious"]),
    (&["deep", "profound", "thorough", "intense", "bottomless", "extensive"], &["shallow", "superficial", "surface"]),
    (&["heavy", "weighty", "dense", "substantial", "burdensome", "massive", "hefty"], &["light", "weightless", "airy"]),
    (&["light", "airy", "gentle", "mild", "delicate", "subtle", "featherweight"], &["heavy", "dense", "intense"]),
    (&["soft", "smooth", "tender", "gentle", "plush", "supple", "mild", "velvety"], &["hard", "rough", "rigid"]),
    (&["rough", "coarse", "uneven", "rugged", "harsh", "jagged", "bumpy"], &["smooth", "soft", "even"]),
    (&["sharp", "keen", "pointed", "acute", "crisp", "precise", "piercing"], &["blunt", "dull", "rounded"]),
    (&["full", "complete", "packed", "filled", "abundant", "loaded", "thorough"], &["empty", "vacant", "incomplete"]),
    (&["empty", "vacant", "blank", "bare", "hollow", "void", "unoccupied"], &["full", "filled", "occupied"]),
    (&["open", "accessible", "available", "unrestricted", "candid", "receptive"], &["closed", "shut", "restricted"]),
    (&["close", "near", "nearby", "adjacent", "intimate", "tight", "proximate"], &["far", "distant", "remote"]),
    (&["far", "distant", "remote", "faraway", "removed", "outlying"], &["close", "near", "nearby"]),
    (&["early", "initial", "prompt", "timely", "advance", "premature", "prior"], &["late", "delayed", "overdue"]),
    (&["late", "delayed", "overdue", "tardy", "belated", "behind", "recent"], &["early", "prompt", "punctual"]),
    (&["common", "usual", "ordinary", "familiar", "standard", "typical", "widespread"], &["rare", "unusual", "unique"]),
    (&["rare", "unusual", "uncommon", "scarce", "exceptional", "unique", "extraordinary"], &["common", "ordinary", "frequent"]),
    (&["same", "identical", "alike", "similar", "equivalent", "matching", "uniform"], &["different", "distinct", "diverse"]),
    (&["different", "distinct", "diverse", "varied", "unlike", "separate", "unique"], &["same", "identical", "similar"]),
    (&["active", "energetic", "lively", "dynamic", "engaged", "busy", "vigorous"], &["passive", "inactive", "idle"]),
    (&["quiet", "silent", "hushed", "still", "muted", "soft", "subdued"], &["loud", "noisy", "boisterous"]),
    (&["loud", "noisy", "booming", "deafening", "resonant", "vocal", "rowdy"], &["quiet", "silent", "soft"]),
    (&["kind", "friendly", "warm", "generous", "caring", "thoughtful", "gracious"], &["cruel", "unkind", "harsh"]),
    (&["fair", "just", "impartial", "balanced", "equitable", "reasonable", "objective"], &["unfair", "biased", "unjust"]),
    (&["honest", "truthful", "sincere", "candid", "frank", "trustworthy", "upright"], &["dishonest", "deceitful", "insincere"]),
    (&["polite", "courteous", "respectful", "civil", "gracious", "tactful"], &["rude", "impolite", "abrupt"]),
    (&["famous", "renowned", "celebrated", "prominent", "well-known", "noted", "acclaimed"], &["unknown", "obscure", "anonymous"]),
    (&["ready", "prepared", "set", "willing", "equipped", "eager", "poised"], &["unprepared", "reluctant", "unready"]),
    (&["sure", "certain", "confident", "convinced", "definite", "positive", "assured"], &["unsure", "uncertain", "doubtful"]),
    (&["free", "independent", "unrestricted", "complimentary", "available", "liberated"], &["restricted", "bound", "costly"]),
    (&["busy", "occupied", "engaged", "hectic", "crowded", "active", "swamped"], &["idle", "free", "quiet"]),
    (&["useful", "helpful", "practical", "valuable", "handy", "effective", "beneficial"], &["useless", "impractical", "worthless"]),
    (&["effective", "efficient", "productive", "capable", "potent", "successful"], &["ineffective", "inefficient", "futile"]),
    (&["interesting", "engaging", "fascinating", "compelling", "intriguing", "captivating"], &["boring", "dull", "tedious"]),
    (&["boring", "dull", "tedious", "monotonous", "uninteresting", "dry", "bland"], &["interesting", "exciting", "engaging"]),
    (&["amazing", "astonishing", "remarkable", "extraordinary", "impressive", "wonderful"], &["ordinary", "unremarkable", "mundane"]),
    (&["funny", "humorous", "amusing", "witty", "comical", "entertaining", "playful"], &["serious", "solemn", "grave"]),
    (&["serious", "solemn", "grave", "earnest", "critical", "severe", "weighty"], &["funny", "playful", "trivial"]),
    (&["special", "unique", "distinctive", "particular", "exceptional", "notable"], &["ordinary", "regular", "standard"]),
    (&["main", "primary", "principal", "central", "chief", "leading", "core"], &["secondary", "minor", "peripheral"]),
    (&["final", "last", "ultimate", "concluding", "closing", "terminal", "decisive"], &["first", "initial", "opening"]),
    (&["first", "initial", "opening", "earliest", "foremost", "primary", "leading"], &["last", "final", "closing"]),
    (&["whole", "entire", "complete", "total", "full", "intact", "comprehensive"], &["partial", "incomplete", "fragment"]),
    (&["part", "piece", "portion", "section", "segment", "component", "element"], &["whole", "entirety", "total"]),
    (&["increase", "grow", "rise", "expand", "boost", "raise", "escalate", "amplify"], &["decrease", "reduce", "shrink"]),
    (&["decrease", "reduce", "lower", "shrink", "decline", "diminish", "drop", "cut"], &["increase", "grow", "expand"]),
    (&["improve", "enhance", "upgrade", "refine", "advance", "elevate", "polish", "better"], &["worsen", "degrade", "decline"]),
    (&["fix", "repair", "mend", "resolve", "correct", "restore", "patch", "remedy"], &["break", "damage", "spoil"]),
    (&["break", "fracture", "crack", "shatter", "damage", "split", "rupture"], &["fix", "repair", "mend"]),
    (&["find", "discover", "locate", "uncover", "detect", "spot", "identify"], &["lose", "misplace", "overlook"]),
    (&["lose", "misplace", "forfeit", "drop", "miss", "surrender"], &["find", "gain", "win"]),
    (&["get", "obtain", "acquire", "receive", "gain", "secure", "earn", "collect"], &["give", "lose", "forfeit"]),
    (&["give", "provide", "offer", "supply", "grant", "deliver", "donate", "present"], &["take", "receive", "withhold"]),
    (&["take", "grab", "seize", "accept", "collect", "claim", "capture", "adopt"], &["give", "release", "refuse"]),
    (&["keep", "retain", "hold", "preserve", "maintain", "save", "store", "guard"], &["discard", "release", "lose"]),
    (&["move", "shift", "transfer", "relocate", "advance", "proceed", "travel"], &["stay", "remain", "halt"]),
    (&["stay", "remain", "linger", "abide", "persist", "wait", "settle"], &["leave", "depart", "move"]),
    (&["go", "leave", "depart", "proceed", "travel", "head", "exit", "advance"], &["stay", "arrive", "return"]),
    (&["come", "arrive", "approach", "reach", "appear", "enter", "return"], &["go", "leave", "depart"]),
    (&["look", "see", "watch", "observe", "view", "examine", "inspect", "notice"], &["ignore", "overlook", "miss"]),
    (&["ask", "inquire", "question", "request", "query", "seek", "solicit"], &["answer", "reply", "respond"]),
    (&["answer", "reply", "respond", "address", "resolve", "solution", "response"], &["ask", "question", "query"]),
    (&["explain", "clarify", "describe", "outline", "detail", "illustrate", "define"], &["confuse", "obscure", "complicate"]),
    (&["understand", "comprehend", "grasp", "realize", "appreciate", "fathom", "recognize"], &["misunderstand", "confuse"]),
    (&["learn", "study", "master", "discover", "absorb", "acquire", "grasp"], &["forget", "unlearn", "ignore"]),
    (&["teach", "instruct", "educate", "train", "guide", "coach", "mentor"], &["learn", "study"]),
    (&["write", "draft", "compose", "author", "record", "pen", "inscribe", "document"], &["erase", "delete"]),
    (&["read", "review", "scan", "peruse", "study", "examine", "browse"], &["skip", "ignore"]),
    (&["check", "verify", "confirm", "inspect", "audit", "test", "review", "validate"], &["ignore", "overlook", "neglect"]),
    (&["plan", "design", "prepare", "arrange", "organize", "schedule", "map", "blueprint"], &["improvise", "neglect"]),
    (&["decide", "choose", "select", "determine", "pick", "opt", "resolve", "settle"], &["hesitate", "waver", "defer"]),
    (&["agree", "consent", "approve", "accept", "concur", "endorse", "align"], &["disagree", "refuse", "oppose"]),
    (&["refuse", "reject", "decline", "deny", "dismiss", "turn down", "oppose"], &["accept", "agree", "approve"]),
    (&["allow", "permit", "enable", "authorize", "let", "grant", "approve"], &["forbid", "prevent", "block"]),
    (&["prevent", "stop", "block", "hinder", "avoid", "prohibit", "forbid", "deter"], &["allow", "enable", "encourage"]),
    (&["try", "attempt", "endeavor", "strive", "test", "experiment", "undertake"], &["quit", "abandon", "give up"]),
    (&["win", "succeed", "triumph", "prevail", "achieve", "accomplish", "excel"], &["lose", "fail"]),
    (&["fail", "fall short", "falter", "miscarry", "collapse", "flounder"], &["succeed", "win", "achieve"]),
    (&["need", "require", "demand", "want", "necessitate", "lack"], &["spare", "have"]),
    (&["want", "desire", "wish", "crave", "seek", "aspire", "prefer"], &["dislike", "reject", "avoid"]),
    (&["like", "enjoy", "appreciate", "favor", "admire", "prefer", "cherish"], &["dislike", "hate", "detest"]),
    (&["love", "adore", "cherish", "treasure", "care for", "devotion", "affection"], &["hate", "despise", "loathe"]),
    (&["problem", "issue", "challenge", "difficulty", "obstacle", "trouble", "complication"], &["solution", "answer", "remedy"]),
    (&["solution", "answer", "remedy", "resolution", "fix", "approach", "key"], &["problem", "issue", "obstacle"]),
    (&["goal", "aim", "objective", "target", "purpose", "ambition", "milestone"], &["distraction", "obstacle"]),
    (&["result", "outcome", "effect", "consequence", "output", "product", "impact"], &["cause", "origin", "source"]),
    (&["reason", "cause", "motive", "basis", "rationale", "grounds", "explanation"], &["result", "effect", "outcome"]),
    (&["method", "way", "approach", "technique", "process", "procedure", "system", "strategy"], &["chaos", "improvisation"]),
    (&["example", "instance", "sample", "illustration", "case", "specimen", "model"], &["exception", "rule"]),
    (&["document", "file", "record", "report", "paper", "manuscript", "brief", "draft"], &[]),
    (&["summary", "overview", "outline", "digest", "abstract", "recap", "synopsis"], &["detail", "elaboration"]),
    (&["detail", "particular", "specific", "aspect", "feature", "point", "element"], &["overview", "summary"]),
    (&["team", "crew", "staff", "squad", "unit", "department", "workforce"], &["individual", "solo"]),
    (&["leader", "chief", "director", "head", "manager", "guide", "captain", "pioneer"], &["follower", "subordinate"]),
    (&["meeting", "conference", "gathering", "session", "assembly", "discussion", "briefing"], &[]),
    (&["project", "initiative", "program", "venture", "effort", "undertaking", "campaign"], &[]),
    (&["data", "information", "facts", "figures", "metrics", "records", "statistics"], &["guesswork", "rumor"]),
    (&["feature", "capability", "function", "attribute", "trait", "characteristic", "property"], &[]),
    (&["style", "design", "format", "appearance", "look", "aesthetic", "manner", "fashion"], &[]),
    (&["value", "worth", "merit", "benefit", "importance", "utility", "significance"], &["worthlessness"]),
    (&["time", "period", "era", "moment", "duration", "interval", "phase", "schedule"], &[]),
    (&["place", "location", "spot", "site", "area", "position", "venue", "region"], &[]),
];

/// Looks up synonyms and antonyms for `raw` (exact match across all clusters, then basic stem fallback).
pub fn lookup(raw: &str) -> (Vec<String>, Vec<String>) {
    let word = raw.trim().to_ascii_lowercase();
    if word.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let direct = collect_for(&word);
    if !direct.0.is_empty() || !direct.1.is_empty() {
        return direct;
    }
    for stem in stems(&word) {
        let found = collect_for(&stem);
        if !found.0.is_empty() || !found.1.is_empty() {
            return found;
        }
    }
    (Vec::new(), Vec::new())
}

fn collect_for(word: &str) -> (Vec<String>, Vec<String>) {
    let mut syns: Vec<String> = Vec::new();
    let mut ants: Vec<String> = Vec::new();
    for (cluster_syns, cluster_ants) in CLUSTERS {
        if cluster_syns.contains(&word) {
            for &s in *cluster_syns {
                if s != word && !syns.iter().any(|x| x == s) {
                    syns.push(s.to_owned());
                }
            }
            for &a in *cluster_ants {
                if !ants.iter().any(|x| x == a) {
                    ants.push(a.to_owned());
                }
            }
        }
    }
    (syns, ants)
}

fn stems(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    for suffix in ["ies", "ing", "ied", "ed", "es", "ly", "er", "est", "s"] {
        if let Some(base) = word.strip_suffix(suffix)
            && base.len() >= 3
        {
            if suffix == "ies" || suffix == "ied" {
                out.push(format!("{base}y"));
            } else {
                out.push(base.to_owned());
                if matches!(suffix, "ing" | "ed" | "er" | "est") {
                    out.push(format!("{base}e"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn bidirectional_synonyms_and_antonyms() {
        let (syns, ants) = lookup("excellent");
        assert!(syns.iter().any(|s| s == "good"), "reverse cluster lookup works: {syns:?}");
        assert!(ants.iter().any(|a| a == "bad"), "antonyms returned: {ants:?}");
    }

    #[test]
    fn stem_fallback_handles_inflected_words() {
        let (syns, _) = lookup("improving");
        assert!(syns.iter().any(|s| s == "enhance"), "stemming matches improve -> enhance: {syns:?}");
        let (syns2, _) = lookup("quickly");
        assert!(syns2.iter().any(|s| s == "fast"), "stemming matches quick -> fast: {syns2:?}");
    }
}
