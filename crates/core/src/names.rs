//! Transformă numele de fișiere din colecții (No-Intro, TOSEC, scenă) în titluri curate.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parsed {
    pub title: String,
    pub year: Option<u16>,
    /// Etichetele din paranteze, cu litere mici.
    pub tags: Vec<String>,
    /// Ordinea discului sau a feței în set (disc 1 fața B = 3).
    pub part: u32,
}

impl Parsed {
    pub fn has(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// Ce distinge un set de altul, fără numărul discului.
    pub fn variant(&self) -> String {
        self.tags.iter().filter(|t| part_of(t).is_none()).cloned().collect::<Vec<_>>().join("|")
    }
}

/// Cheie de comparație: litere mici ASCII, cifre și spații simple.
pub fn key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = fold(c);
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c == '\'' || c == '’' || c == '`' {
            continue;
        } else if !out.is_empty() && !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// Cheia de grupare: fără articolul de la început și cu numerele romane finale scrise cu cifre.
pub fn group_key(s: &str) -> String {
    let mut k = key(s);
    if let Some((a, b)) = k.rsplit_once(' ') {
        // „X” și „V” singure sunt de obicei litere din titlu.
        let roman = ["ii", "iii", "iv", "vi", "vii", "viii", "ix"];
        if let Some(i) = roman.iter().position(|r| *r == b) {
            k = format!("{a} {}", ["2", "3", "4", "6", "7", "8", "9"][i]);
        }
    }
    for a in ["the ", "a ", "an "] {
        if let Some(rest) = k.strip_prefix(a) {
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    k
}

/// Text pentru programe fără Unicode: diacriticele devin litere simple, iar restul dispare.
pub fn ascii(s: &str) -> String {
    s.chars().map(fold).map(|c| match c { '’' | '„' | '”' | '“' => '\'', '–' | '—' => '-', c => c }).filter(|c| c.is_ascii() && !c.is_ascii_control()).collect()
}

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ă' => 'a',
        'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' | 'Ă' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ñ' => 'n',
        'ç' => 'c',
        'ș' | 'ş' => 's',
        'Ș' | 'Ş' => 'S',
        'ț' | 'ţ' => 't',
        'Ț' | 'Ţ' => 'T',
        c => c,
    }
}

fn year_of(s: &str) -> Option<u16> {
    let y: u16 = s.get(..4)?.parse().ok()?;
    let rest = &s[4..];
    ((1975..=2030).contains(&y) && (rest.is_empty() || rest.starts_with('-'))).then_some(y)
}

/// `disk 1 side b`, `side 2`, `tape 1 of 2` devin un număr de ordine.
fn part_of(tag: &str) -> Option<u32> {
    let words: Vec<&str> = tag.split([' ', '-', '_']).filter(|w| !w.is_empty()).collect();
    let (mut disk, mut side, mut found) = (0u32, 0u32, false);
    let mut i = 0;
    while i < words.len() {
        match words[i] {
            "disk" | "disc" | "tape" | "side" | "part" | "file" => {
                let v = words.get(i + 1)?;
                let n = match v.parse::<u32>() {
                    Ok(n) => n,
                    Err(_) if v.len() == 1 => (v.as_bytes()[0] as u32).checked_sub(b'a' as u32)? + 1,
                    Err(_) => return None,
                };
                if words[i] == "side" { side = n } else { disk = n }
                found = true;
                i += 2;
            }
            "of" => i += 2,
            _ => return None,
        }
    }
    found.then(|| disk.max(1) * 10 + side)
}

fn split_camel(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::new();
    for (i, &c) in cs.iter().enumerate() {
        if i > 0 {
            let p = cs[i - 1];
            let next_lower = cs.get(i + 1).is_some_and(|n| n.is_lowercase());
            let boundary = (p.is_lowercase() && c.is_uppercase())
                || (p.is_uppercase() && c.is_uppercase() && next_lower)
                || (p.is_alphabetic() && c.is_ascii_digit() && p.is_lowercase());
            if boundary {
                out.push(' ');
            }
        }
        out.push(c);
    }
    out
}

pub fn parse(stem: &str) -> Parsed {
    let mut p = Parsed::default();
    let mut bare = String::new();
    let mut cur = String::new();
    let mut close: Option<char> = None;
    for c in stem.chars() {
        match (close, c) {
            (None, '(') | (None, '[') => {
                close = Some(if c == '(' { ')' } else { ']' });
                cur.clear();
            }
            (Some(e), c) if c == e => {
                let t = cur.trim().to_lowercase();
                if let Some(n) = part_of(&t) {
                    p.part = n;
                }
                if p.year.is_none() {
                    p.year = year_of(&t);
                }
                if !t.is_empty() {
                    p.tags.push(t);
                }
                close = None;
            }
            (Some(_), c) => cur.push(c),
            (None, c) => bare.push(c),
        }
    }
    if close.is_some() {
        bare.push_str(&cur);
    }

    let mut s = bare.trim().to_string();
    // „Robots+D_GP”: sufixul de trainer lipit de titlu nu face parte din nume.
    if let Some(i) = s.find('+') {
        let glued = i > 0 && !s[..i].ends_with(' ');
        if glued && s[i + 1..].starts_with(|c: char| c.is_ascii_alphanumeric()) && s.len() - i <= 8 {
            s.truncate(i);
        }
    }
    let underscored = !s.contains(' ') && s.contains('_');
    if !s.contains(' ') {
        s = if s.contains('_') {
            s.replace('_', " ")
        } else if s.matches('-').count() + s.matches('.').count() >= 1 && !s.starts_with(|c: char| c.is_ascii_digit()) {
            s.replace(['-', '.'], " ")
        } else {
            split_camel(&s)
        };
    }

    let mut words: Vec<String> = s.split_whitespace().map(String::from).collect();
    // „333_Terra_Cresta_1986_Imagine”: număr de catalog, titlu, an, editor.
    if underscored {
        if let Some(i) = words.iter().skip(1).position(|w| w.len() == 4 && year_of(w).is_some()).map(|i| i + 1) {
            p.year = p.year.or(year_of(&words[i]));
            let catalogued = words[0].chars().all(|c| c.is_ascii_digit()) && i > 1;
            words.truncate(i);
            if catalogued {
                words.remove(0);
            }
        }
    }
    // „Microprose Soccer Side 1 - 6 A Side”
    for i in 1..words.len().saturating_sub(1) {
        let w = words[i].to_lowercase();
        let v = words[i + 1].to_lowercase();
        if matches!(w.as_str(), "side" | "disk" | "disc" | "tape") && v.len() == 1 && v.chars().all(|c| c.is_ascii_alphanumeric()) {
            if let Some(n) = part_of(&format!("{w} {v}")) {
                p.part = n;
                words.truncate(i);
                break;
            }
        }
    }
    while words.last().is_some_and(|w| w.chars().all(|c| c == '-' || c == ',')) {
        words.pop();
    }
    let mut t = words.join(" ");
    // „Last Ninja, The - Remix” -> „The Last Ninja - Remix”
    for art in ["The", "A", "An", "Die", "Der", "Das", "Le", "La", "Les", "Los", "El", "Il"] {
        let pat = format!(", {art}");
        if let Some(i) = t.find(&pat) {
            let after = &t[i + pat.len()..];
            if after.is_empty() || after.starts_with(" -") {
                t = format!("{art} {}{}", &t[..i], after);
                break;
            }
        }
    }
    if !t.chars().any(|c| c.is_uppercase()) || t.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()) && t.contains(' ') {
        t = title_case(&t);
    }
    p.title = if t.is_empty() { stem.trim().to_string() } else { t };
    p
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if w.len() > 1 && w.chars().all(|c| matches!(c.to_ascii_lowercase(), 'i' | 'v' | 'x')) {
                return w.to_uppercase();
            }
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_intro() {
        let p = parse("Aliants - The Desperate Battle for Earth (USA) (Disk 1 Side B)");
        assert_eq!(p.title, "Aliants - The Desperate Battle for Earth");
        assert_eq!(p.part, 12);
        assert_eq!(p.variant(), "usa");
        assert_eq!(parse("$100,000 Pyramid, The (USA)").title, "The $100,000 Pyramid");
        assert_eq!(parse("American Challenge, The - A Sailing Simulation (USA)").title, "The American Challenge - A Sailing Simulation");
    }

    #[test]
    fn tosec_and_scene() {
        let p = parse("Hacker 2 (1989-07-01)(Federal Cracking Crew)");
        assert_eq!((p.title.as_str(), p.year), ("Hacker 2", Some(1989)));
        let p = parse("333_Terra_Cresta_1986_Imagine");
        assert_eq!((p.title.as_str(), p.year), ("Terra Cresta", Some(1986)));
        assert_eq!(parse("AttackOfThePETSCIIRobots+D_GP").title, "Attack Of The PETSCII Robots");
        let p = parse("Microprose_Soccer_Side_1_-_6_A_Side");
        assert_eq!((p.title.as_str(), p.part), ("Microprose Soccer", 11));
        assert_eq!(parse("International Karate +").title, "International Karate +");
        assert_eq!(parse("manicminer").title, "Manicminer");
        assert_eq!(parse("Bomberland v1.1 (sd2iec)").title, "Bomberland v1.1");
    }

    #[test]
    fn keys() {
        assert_eq!(key("Sam’s Journey"), "sams journey");
        assert_eq!(group_key("The Last Ninja"), "last ninja");
        assert_eq!(group_key("Last Ninja II"), group_key("Last Ninja 2"));
        assert_eq!(key("R-Type"), "r type");
    }
}
