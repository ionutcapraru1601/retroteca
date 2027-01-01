//! Atelierul: transformă un listing BASIC în casetă ZX Spectrum (`.tap`) sau program C64 (`.prg`)
//! și găsește greșelile înainte ca programul să ajungă în emulator.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Problem {
    /// Linia BASIC (10, 20…), nu rândul din text.
    pub line: u32,
    /// Cod tradus în interfață.
    pub code: &'static str,
    pub detail: String,
}

const ZX_TOKENS: &[&str] = &[
    "RND", "INKEY$", "PI", "FN", "POINT", "SCREEN$", "ATTR", "AT", "TAB", "VAL$", "CODE", "VAL", "LEN", "SIN", "COS", "TAN", "ASN", "ACS", "ATN", "LN", "EXP", "INT", "SQR", "SGN", "ABS",
    "PEEK", "IN", "USR", "STR$", "CHR$", "NOT", "BIN", "OR", "AND", "<=", ">=", "<>", "LINE", "THEN", "TO", "STEP", "DEF FN", "CAT", "FORMAT", "MOVE", "ERASE", "OPEN #", "CLOSE #", "MERGE",
    "VERIFY", "BEEP", "CIRCLE", "INK", "PAPER", "FLASH", "BRIGHT", "INVERSE", "OVER", "OUT", "LPRINT", "LLIST", "STOP", "READ", "DATA", "RESTORE", "NEW", "BORDER", "CONTINUE", "DIM", "REM",
    "FOR", "GO TO", "GO SUB", "INPUT", "LOAD", "LIST", "LET", "PAUSE", "NEXT", "POKE", "PRINT", "PLOT", "RUN", "SAVE", "RANDOMIZE", "IF", "CLS", "DRAW", "CLEAR", "RETURN", "COPY",
];

const C64_TOKENS: &[&str] = &[
    "END", "FOR", "NEXT", "DATA", "INPUT#", "INPUT", "DIM", "READ", "LET", "GOTO", "RUN", "IF", "RESTORE", "GOSUB", "RETURN", "REM", "STOP", "ON", "WAIT", "LOAD", "SAVE", "VERIFY", "DEF", "POKE",
    "PRINT#", "PRINT", "CONT", "LIST", "CLR", "CMD", "SYS", "OPEN", "CLOSE", "GET", "NEW", "TAB(", "TO", "FN", "SPC(", "THEN", "NOT", "STEP", "+", "-", "*", "/", "^", "AND", "OR", ">", "=", "<",
    "SGN", "INT", "ABS", "USR", "FRE", "POS", "SQR", "RND", "LOG", "EXP", "COS", "SIN", "TAN", "ATN", "PEEK", "LEN", "STR$", "VAL", "ASC", "CHR$", "LEFT$", "RIGHT$", "MID$", "GO",
];

struct Line {
    no: u32,
    text: String,
}

fn split(code: &str, max: u32) -> (Vec<Line>, Vec<Problem>) {
    let (mut v, mut p): (Vec<Line>, Vec<Problem>) = (vec![], vec![]);
    for raw in code.lines() {
        let l = raw.trim();
        if l.is_empty() {
            continue;
        }
        let digits = l.bytes().take_while(|b| b.is_ascii_digit()).count();
        let last = v.last().map(|l| l.no).unwrap_or(0);
        let Ok(no) = l[..digits].parse::<u32>() else {
            p.push(Problem { line: last, code: "no_number", detail: l.chars().take(40).collect() });
            continue;
        };
        if no > max || (no == 0 && max < 10_000) {
            p.push(Problem { line: no, code: "number_range", detail: max.to_string() });
        }
        if no <= last && !v.is_empty() {
            p.push(Problem { line: no, code: "order", detail: last.to_string() });
        }
        v.push(Line { no, text: l[digits..].trim().to_string() });
    }
    if v.is_empty() {
        p.push(Problem { line: 0, code: "empty", detail: String::new() });
    }
    (v, p)
}

/// Textul fără șiruri și comentarii, pentru verificările comune.
fn outside(text: &str) -> String {
    let (mut out, mut q) = (String::new(), false);
    for c in text.chars() {
        if c == '"' {
            q = !q;
            out.push('"');
        } else if !q {
            out.push(c.to_ascii_uppercase());
        }
        if !q && out.trim_end().ends_with("REM") {
            let before = &out.trim_end()[..out.trim_end().len() - 3];
            if before.is_empty() || !before.ends_with(|c: char| c.is_ascii_alphanumeric()) {
                break;
            }
        }
    }
    out
}

fn common(lines: &[Line], p: &mut Vec<Problem>) {
    let numbers: std::collections::HashSet<u32> = lines.iter().map(|l| l.no).collect();
    for l in lines {
        let o = outside(&l.text);
        if let Some(c) = l.text.chars().find(|c| !c.is_ascii() && *c != '£' && *c != 'π') {
            p.push(Problem { line: l.no, code: "bad_char", detail: c.to_string() });
        }
        let (a, b) = (o.matches('(').count(), o.matches(')').count());
        if a != b {
            p.push(Problem { line: l.no, code: "parens", detail: format!("( {a} · ) {b}") });
        }
        for w in ["GO TO", "GOTO", "GO SUB", "GOSUB", "THEN", "RESTORE", "RUN"] {
            for (i, _) in o.match_indices(w) {
                // Ținte constante, inclusiv lista de la ON … GOTO 10,20.
                for t in o[i + w.len()..].split(',') {
                    let t = t.trim_start();
                    let d: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
                    let rest = t[d.len()..].trim_start();
                    if d.is_empty() || !(rest.is_empty() || rest.starts_with([':', ','])) && !w.starts_with("GO") {
                        break;
                    }
                    if !(rest.is_empty() || rest.starts_with(':')) && !t[d.len()..].is_empty() {
                        break; // expresie, de exemplu GO TO 100*n
                    }
                    if d.parse::<u32>().is_ok_and(|n| !numbers.contains(&n)) {
                        p.push(Problem { line: l.no, code: "no_target", detail: d });
                    }
                }
            }
        }
    }
}

/// `Err` = greșelile găsite. `Ok` = octeții fișierului și extensia lui.
pub fn build(system: &str, name: &str, code: &str) -> Result<(Vec<u8>, &'static str), Vec<Problem>> {
    if system == "c64" {
        let (lines, mut p) = split(code, 63_999);
        common(&lines, &mut p);
        let b = c64(&lines, code.to_uppercase().contains("CHR$(14)"), &mut p);
        if b.len() > 38_911 {
            p.push(Problem { line: 0, code: "too_long", detail: b.len().to_string() });
        }
        return if p.is_empty() { Ok((b, "prg")) } else { Err(p) };
    }
    let (lines, mut p) = split(code, 9_999);
    common(&lines, &mut p);
    let b = zx(&lines, &mut p);
    if b.len() > 40_000 {
        p.push(Problem { line: 0, code: "too_long", detail: b.len().to_string() });
    }
    if p.is_empty() { Ok((tap(name, &b, lines[0].no as u16), "tap")) } else { Err(p) }
}

// ---------- ZX Spectrum ----------

fn zx_token(i: usize) -> u8 {
    0xA5 + i as u8
}

/// Cel mai lung cuvânt-cheie de la începutul textului; spațiile din „GO TO” sunt opționale.
fn zx_keyword(s: &str) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for (i, k) in ZX_TOKENS.iter().enumerate() {
        let (mut n, mut ok) = (0, true);
        for c in k.bytes() {
            let r = &s.as_bytes()[n..];
            if c == b' ' {
                n += r.iter().take_while(|b| **b == b' ').count();
            } else if r.first().is_some_and(|b| b.to_ascii_uppercase() == c) {
                n += 1;
            } else {
                ok = false;
                break;
            }
        }
        // Un cuvânt-cheie se termină unde se termină cuvântul: „tot” nu conține TO.
        let word = k.ends_with(|c: char| c.is_ascii_alphabetic());
        if ok && word && s.as_bytes().get(n).is_some_and(|b| b.is_ascii_alphabetic()) {
            ok = false;
        }
        if ok && best.is_none_or(|(_, l)| n > l) {
            best = Some((i, n));
        }
    }
    best
}

/// Numărul în forma pe 5 octeți pe care o citește interpretorul.
fn zx_number(v: f64) -> [u8; 5] {
    if v.fract() == 0.0 && (0.0..65536.0).contains(&v) {
        let n = v as u16;
        return [0, 0, n as u8, (n >> 8) as u8, 0];
    }
    if v <= 0.0 {
        return [0; 5];
    }
    let mut e = v.log2().floor() as i32 + 1;
    let mut m = (v / 2f64.powi(e) * 4294967296.0).round();
    if m >= 4294967296.0 {
        m /= 2.0;
        e += 1;
    }
    let m = m as u32 & 0x7FFF_FFFF;
    let b = m.to_be_bytes();
    [(e + 128) as u8, b[0], b[1], b[2], b[3]]
}

fn zx(lines: &[Line], p: &mut Vec<Problem>) -> Vec<u8> {
    let first_command = ZX_TOKENS.iter().position(|t| *t == "DEF FN").unwrap_or(0);
    let mut out = vec![];
    for l in lines {
        let mut b: Vec<u8> = vec![];
        let t: Vec<char> = l.text.chars().collect();
        let (mut i, mut start, mut bin, mut def_fn) = (0, true, false, 0u8);
        while i < t.len() {
            let c = t[i];
            let rest: String = t[i..].iter().map(|c| if c.is_ascii() { *c } else { '?' }).collect();
            if c == ' ' {
                i += 1;
                continue;
            }
            if c == '"' {
                let Some(end) = zx_string(&t, i, &mut b, l.no, p) else { break };
                i = end;
                start = false;
                continue;
            }
            if c == ':' {
                b.push(b':');
                (i, start, bin) = (i + 1, true, false);
                continue;
            }
            let kw = zx_keyword(&rest);
            if start {
                match kw {
                    Some((k, _)) if k >= first_command && !matches!(ZX_TOKENS[k], "THEN" | "TO" | "STEP" | "LINE") => {}
                    _ => p.push(Problem { line: l.no, code: "no_command", detail: rest.split([' ', '=', ':']).next().unwrap_or_default().chars().take(20).collect() }),
                }
                start = false;
            }
            if let Some((k, n)) = kw {
                b.push(zx_token(k));
                i += n;
                match ZX_TOKENS[k] {
                    "REM" => {
                        b.extend(t[i..].iter().skip_while(|c| **c == ' ').map(|c| zx_char(*c)));
                        break;
                    }
                    "THEN" => start = true,
                    "BIN" => bin = true,
                    "DEF FN" => def_fn = 1,
                    _ => {}
                }
                continue;
            }
            if c.is_ascii_digit() || c == '.' && t.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
                let mut j = i;
                while j < t.len() && (t[j].is_ascii_digit() || t[j] == '.') {
                    j += 1;
                }
                if j < t.len() && t[j].eq_ignore_ascii_case(&'e') && !bin {
                    let s = j + 1 + usize::from(matches!(t.get(j + 1), Some('+' | '-')));
                    if t.get(s).is_some_and(|c| c.is_ascii_digit()) {
                        j = s;
                        while j < t.len() && t[j].is_ascii_digit() {
                            j += 1;
                        }
                    }
                }
                let s: String = t[i..j].iter().collect();
                let v = if bin { u32::from_str_radix(&s, 2).ok().map(f64::from) } else { s.parse::<f64>().ok() };
                match v {
                    Some(v) => {
                        b.extend(s.bytes());
                        b.push(0x0E);
                        b.extend(zx_number(v));
                    }
                    None => p.push(Problem { line: l.no, code: "bad_number", detail: s }),
                }
                (i, bin) = (j, false);
                continue;
            }
            if c.is_ascii_alphabetic() {
                while i < t.len() && t[i].is_ascii_alphanumeric() {
                    b.push(t[i] as u8);
                    i += 1;
                }
                if t.get(i) == Some(&'$') {
                    b.push(b'$');
                    i += 1;
                }
                // Parametrii din DEF FN au loc rezervat pentru valoare.
                if def_fn == 2 {
                    b.push(0x0E);
                    b.extend([0; 5]);
                }
                continue;
            }
            if def_fn == 1 && c == '(' {
                def_fn = 2;
            } else if def_fn == 2 && c == ')' {
                def_fn = 0;
            }
            b.push(zx_char(c));
            i += 1;
        }
        b.push(0x0D);
        out.extend((l.no as u16).to_be_bytes());
        out.extend((b.len() as u16).to_le_bytes());
        out.extend(b);
    }
    out
}

fn zx_char(c: char) -> u8 {
    match c {
        '£' => 0x60,
        '^' => 0x5E,
        c if c.is_ascii() => c as u8,
        _ => b'?',
    }
}

/// Șir între ghilimele. Secvențele `\a`…`\u` sunt caractere definite de utilizator, `\*` este ©.
fn zx_string(t: &[char], from: usize, b: &mut Vec<u8>, line: u32, p: &mut Vec<Problem>) -> Option<usize> {
    b.push(b'"');
    let mut i = from + 1;
    while i < t.len() {
        match t[i] {
            '"' => {
                b.push(b'"');
                return Some(i + 1);
            }
            '\\' => {
                let c = t.get(i + 1).copied().unwrap_or(' ').to_ascii_lowercase();
                match c {
                    'a'..='u' => b.push(0x90 + (c as u8 - b'a')),
                    '*' => b.push(0x7F),
                    '\\' => b.push(b'\\'),
                    '#' => b.push(0x8F),
                    _ => p.push(Problem { line, code: "bad_escape", detail: format!("\\{c}") }),
                }
                i += 2;
            }
            c => {
                b.push(zx_char(c));
                i += 1;
            }
        }
    }
    p.push(Problem { line, code: "open_quote", detail: String::new() });
    None
}

fn tap(name: &str, prog: &[u8], start: u16) -> Vec<u8> {
    let block = |flag: u8, body: &[u8]| {
        let mut v = ((body.len() + 2) as u16).to_le_bytes().to_vec();
        v.push(flag);
        v.extend_from_slice(body);
        v.push(body.iter().fold(flag, |a, b| a ^ b));
        v
    };
    let mut h = vec![0u8];
    let n: Vec<u8> = name.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).map(|c| c as u8).chain(std::iter::repeat(b' ')).take(10).collect();
    h.extend(n);
    h.extend((prog.len() as u16).to_le_bytes());
    h.extend(start.to_le_bytes());
    h.extend((prog.len() as u16).to_le_bytes());
    [block(0, &h), block(0xFF, prog)].concat()
}

// ---------- Commodore 64 ----------

const PET: &[(&str, u8)] = &[
    ("clr", 147), ("clear", 147), ("home", 19), ("down", 17), ("up", 145), ("rght", 29), ("right", 29), ("left", 157), ("rvon", 18), ("rvs on", 18), ("rvof", 146), ("rvs off", 146), ("blk", 144),
    ("black", 144), ("wht", 5), ("white", 5), ("red", 28), ("cyn", 159), ("cyan", 159), ("pur", 156), ("purple", 156), ("grn", 30), ("green", 30), ("blu", 31), ("blue", 31), ("yel", 158),
    ("yellow", 158), ("orng", 129), ("orange", 129), ("brn", 149), ("brown", 149), ("lred", 150), ("pink", 150), ("gry1", 151), ("gry2", 152), ("lgrn", 153), ("lblu", 154), ("gry3", 155), ("space", 32),
];

fn pet(c: char, mixed: bool) -> u8 {
    match c {
        'a'..='z' => c as u8 - 32,
        'A'..='Z' if mixed => c as u8 + 128,
        '£' => 92,
        'π' => 255,
        '_' => 164,
        c if c.is_ascii() => c as u8,
        _ => b'?',
    }
}

fn c64(lines: &[Line], mixed: bool, p: &mut Vec<Problem>) -> Vec<u8> {
    let mut out = 0x0801u16.to_le_bytes().to_vec();
    let mut addr = 0x0801u32;
    for l in lines {
        let t: Vec<char> = l.text.chars().collect();
        let (mut b, mut i, mut start, mut data): (Vec<u8>, usize, bool, bool) = (vec![], 0, true, false);
        let mut run = 0; // litere de variabilă imediat înainte
        while i < t.len() {
            let c = t[i];
            if c == '"' {
                b.push(b'"');
                i += 1;
                while i < t.len() && t[i] != '"' {
                    if t[i] == '{' {
                        let end = t[i..].iter().position(|c| *c == '}').map(|n| i + n);
                        let code = end.map(|e| t[i + 1..e].iter().collect::<String>().to_lowercase()).unwrap_or_default();
                        let v = code.strip_prefix('$').and_then(|h| u8::from_str_radix(h, 16).ok()).or_else(|| PET.iter().find(|(n, _)| *n == code).map(|(_, v)| *v));
                        match (v, end) {
                            (Some(v), Some(e)) => {
                                b.push(v);
                                i = e + 1;
                            }
                            _ => {
                                p.push(Problem { line: l.no, code: "bad_escape", detail: format!("{{{code}}}") });
                                i = end.map(|e| e + 1).unwrap_or(t.len());
                            }
                        }
                        continue;
                    }
                    b.push(pet(t[i], mixed));
                    i += 1;
                }
                b.push(b'"');
                i += 1;
                (start, run) = (false, 0);
                continue;
            }
            if c == ':' {
                b.push(b':');
                (i, start, data, run) = (i + 1, true, false, 0);
                continue;
            }
            if c == ' ' || data {
                b.push(pet(c, false));
                i += 1;
                run = 0;
                continue;
            }
            let up: String = t[i..].iter().take(8).map(|c| c.to_ascii_uppercase()).collect();
            // Interpretorul caută cuvintele în ordinea tabelei, oriunde în text.
            let kw = if c == '?' { Some((25, 1)) } else { C64_TOKENS.iter().position(|k| up.starts_with(k)).map(|k| (k, C64_TOKENS[k].len())) };
            if let Some((k, n)) = kw {
                let word = C64_TOKENS[k];
                let letters = word.starts_with(|c: char| c.is_ascii_alphabetic());
                let after = t.get(i + n).is_some_and(|c| c.is_ascii_alphabetic());
                if letters && run > 0 && after {
                    let from = i - run;
                    let w: String = t[from..].iter().take_while(|c| c.is_ascii_alphanumeric()).collect();
                    p.push(Problem { line: l.no, code: "hidden_word", detail: format!("{} ({word})", w.to_uppercase()) });
                }
                if start && (k > 34 && word != "GO") {
                    p.push(Problem { line: l.no, code: "no_command", detail: up.chars().take_while(|c| c.is_ascii_alphanumeric()).collect() });
                }
                b.push(0x80 + k as u8);
                i += n;
                (start, run) = (word == "THEN", 0);
                if word == "REM" {
                    b.extend(t[i..].iter().map(|c| pet(*c, false)));
                    break;
                }
                data = word == "DATA";
                continue;
            }
            if start && c.is_ascii_digit() {
                // THEN 100 este permis.
                if b.last() != Some(&0xA7) && !b.iter().rev().skip_while(|x| **x == b' ').next().is_some_and(|x| *x == 0xA7) {
                    p.push(Problem { line: l.no, code: "no_command", detail: c.to_string() });
                }
            } else if start && c.is_ascii_alphabetic() && !l.text[l.text.char_indices().nth(i).map(|x| x.0).unwrap_or(0)..].split(':').next().unwrap_or_default().contains('=') {
                p.push(Problem { line: l.no, code: "no_command", detail: t[i..].iter().take_while(|c| c.is_ascii_alphanumeric()).collect() });
            }
            start = false;
            run = if c.is_ascii_alphabetic() || run > 0 && c.is_ascii_digit() { run + 1 } else { 0 };
            b.push(pet(c, false));
            i += 1;
        }
        if b.len() > 250 {
            p.push(Problem { line: l.no, code: "line_long", detail: b.len().to_string() });
        }
        addr += b.len() as u32 + 5;
        out.extend((addr as u16).to_le_bytes());
        out.extend((l.no as u16).to_le_bytes());
        out.extend(b);
        out.push(0);
    }
    out.extend([0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_tables() {
        let zx = |s: &str| zx_token(ZX_TOKENS.iter().position(|t| *t == s).unwrap());
        assert_eq!((zx("COPY"), zx("PRINT"), zx("DEF FN"), zx("GO TO"), zx("BORDER")), (0xFF, 0xF5, 0xCE, 0xEC, 0xE7));
        let c = |s: &str| 0x80 + C64_TOKENS.iter().position(|t| *t == s).unwrap() as u8;
        assert_eq!((c("PRINT"), c("GOTO"), c("THEN"), c("CHR$"), c("GO"), c("=")), (0x99, 0x89, 0xA7, 0xC7, 0xCB, 0xB2));
    }

    #[test]
    fn zx_line_bytes() {
        let (t, e) = build("zx", "TEST", "10 BORDER 1: print \"Hi\"\n20 GOTO 10").unwrap();
        assert_eq!(e, "tap");
        let prog = &t[21 + 3..t.len() - 1];
        assert_eq!(&prog[..13], &[0, 10, 15, 0, 0xE7, b'1', 0x0E, 0, 0, 1, 0, 0, b':']);
        assert_eq!(&prog[13..19], &[0xF5, b'"', b'H', b'i', b'"', 0x0D]);
        assert_eq!(&prog[19..24], &[0, 20, 10, 0, 0xEC]);
        // Suma de control a fiecărui bloc este zero.
        assert_eq!(t[2..21].iter().fold(0, |a, b| a ^ b), 0);
        assert_eq!(t[23..].iter().fold(0, |a, b| a ^ b), 0);
    }

    #[test]
    fn zx_numbers() {
        assert_eq!(zx_number(0.5), [0x80, 0, 0, 0, 0]);
        assert_eq!(zx_number(0.1), [0x7D, 0x4C, 0xCC, 0xCC, 0xCD]);
        assert_eq!(zx_number(65535.0), [0, 0, 255, 255, 0]);
        assert_eq!(zx_number(65536.0), [0x91, 0, 0, 0, 0]);
    }

    #[test]
    fn zx_mistakes() {
        let e = build("zx", "T", "10 x=1\n20 GO TO 55\n30 PRINT \"a\nhello").unwrap_err();
        let c: Vec<_> = e.iter().map(|p| (p.line, p.code)).collect();
        assert!(c.contains(&(10, "no_command")) && c.contains(&(20, "no_target")) && c.contains(&(30, "open_quote")) && c.contains(&(30, "no_number")), "{c:?}");
        assert!(build("zx", "T", "10 LET total=5: IF total>3 THEN LET tot2=1\n20 DEF FN a(x)=x*2: GO TO 10*total").is_ok());
    }

    #[test]
    fn c64_bytes_and_mistakes() {
        let (b, e) = build("c64", "T", "10 PRINT\"{clr}HI\":X=PEEK(53280)\n20 IF X>1 THEN 10").unwrap();
        assert_eq!((e, &b[..2]), ("prg", &[1u8, 8][..]));
        assert_eq!(&b[4..12], &[10, 0, 0x99, b'"', 147, b'H', b'I', b'"']);
        let next = u16::from_le_bytes([b[2], b[3]]) as usize - 0x0801 + 2;
        assert_eq!(b[next - 1], 0);
        assert_eq!(&b[b.len() - 3..], &[0, 0, 0]);
        let e = build("c64", "T", "10 SCORE=1\n20 GOSUB 99\n30 HELLO\n40 PRINT \"{foo}\"").unwrap_err();
        let c: Vec<_> = e.iter().map(|p| (p.line, p.code)).collect();
        assert_eq!(c.iter().filter(|x| ["hidden_word", "no_target", "no_command", "bad_escape"].contains(&x.1)).count(), 4, "{c:?}");
        assert!(build("c64", "T", "10 FORI=1TO10:READA:NEXT\n20 DATA 1,2,SCORE\n30 ON X GOTO 10,20\n40 A$=LEFT$(B$,2):SC=SC+1").is_ok());
    }
}
