//! Atelierul AI: Claude prin SDK-ul oficial sau un model local (Ollama, LM Studio).
//! Listingul primit este verificat; greșelile se întorc la model, de cel mult două ori.

use crate::{blocking, St};
use anthropic::types::beta::messages::{BetaEffortLevel, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, MessageCreateParams};
use retroteca_core::{basic, model::*};
use serde_json::{json, Value};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, State};

pub const CLAUDE: &str = "claude-opus-5-6";

#[derive(Default, Clone)]
pub struct Busy {
    running: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

/// Cheia stă în seiful sistemului (Windows Credential Manager, Secret Service), nu în setări.
fn entry() -> Result<keyring::Entry> {
    keyring::Entry::new("Retroteca", "anthropic-api-key").or_else(|e| err("keyring", e))
}

fn key() -> Option<String> {
    entry().ok().and_then(|e| e.get_password().ok())
}

#[tauri::command]
pub async fn ai_key_set(key: String) -> Result<()> {
    blocking(move || {
        let e = entry()?;
        if key.trim().is_empty() {
            return match e.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(x) => err("keyring", x),
            };
        }
        e.set_password(key.trim()).or_else(|x| err("keyring", x))
    })
    .await
}

#[tauri::command]
pub async fn ai_key_status() -> Result<bool> {
    blocking(|| Ok(key().is_some())).await
}

const ZX: &str = "You write games in Sinclair BASIC for the ZX Spectrum 48K.
Rules the listing must follow:
- Every statement starts with a keyword; assignments need LET.
- Put spaces around keywords. Use GO TO and GO SUB. There is no ELSE, WHILE or MOD.
- String variables are one letter plus $. FOR variables are one letter. Arrays are one letter and need DIM.
- The screen is 22 rows (0-21) by 32 columns. PRINT AT row,column;
- Graphics you define yourself go in DATA lines and are POKEd to USR \"a\" and so on. Write such a character inside a string as \\a to \\u.
- Use INKEY$ for keys and show the keys on screen. Use BEEP sparingly, because it stops the program.
- Line numbers go from 1 to 9999.";

const C64: &str = "You write games in Commodore 64 BASIC V2.
Rules the listing must follow:
- Variable names have one or two letters and must not contain a keyword (no TO, OR, IF, ON, FN, GO inside names).
- There is no ELSE and no PRINT AT. Move the cursor with control codes written in braces inside strings:
  {clr} {home} {down} {up} {left} {right} {rvon} {rvof} {wht} {red} {cyn} {pur} {grn} {blu} {yel} {orng} {$xx}
- The screen is 25 rows by 40 columns, screen memory 1024, colour memory 55296, border 53280, background 53281.
- Sprites: data from DATA lines into 832-894, pointers at 2040-2047, VIC registers from 53248. Sound: SID from 54272.
- Read the joystick in port 2 with PEEK(56320), and use GET for keys.
- Keep lines under 200 characters. Line numbers go from 1 to 63999.";

const COMMON: &str = "
Make an original game: your own name, characters and graphics, not a copy of a published game.
The program must be complete: title screen, instructions, score, an end and a way to play again.
Keep it short enough to run at a playable speed in BASIC.
Write the texts shown on screen in the language the user writes in, without accented letters.
Answer with two sentences about the game and its keys, then one ```basic block with the whole listing and nothing after it.";

/// Ultimul bloc de cod; un model local poate uita marcajele.
fn listing(t: &str) -> String {
    let parts: Vec<&str> = t.split("```").collect();
    let block = if parts.len() >= 2 { parts.iter().skip(1).step_by(2).next_back().copied() } else { None };
    let body = block.map(|b| b.split_once('\n').map(|(_, r)| r).unwrap_or(b)).unwrap_or(t);
    body.lines().map(str::trim).filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).collect::<Vec<_>>().join("\n")
}

fn about(t: &str) -> String {
    t.split("```").next().unwrap_or_default().trim().chars().take(600).collect()
}

type Turn = (bool, String); // (utilizator, text)

async fn claude(key: &str, model: &str, system: &str, turns: &[Turn], busy: &Busy, emit: &(dyn Fn(&str) + Sync)) -> Result<String> {
    let client = anthropic::Client::new(key).or_else(|e| err("ai_failed", e))?;
    let msgs: Vec<BetaMessageParam> = turns.iter().map(|(u, t)| if *u { BetaMessageParam::user(t.as_str()) } else { BetaMessageParam::assistant(t.as_str()) }).collect();
    // Dacă filtrele refuză din greșeală, cererea este reluată automat pe alt model Claude.
    let params = MessageCreateParams::new(model, msgs, 64_000)
        .system(system)
        .output_config(BetaOutputConfig::new().effort(BetaEffortLevel::Medium))
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    let bad = |e: String| -> Error { Error { code: "ai_failed".into(), detail: e } };
    let mut stream = client.beta().messages().create_stream(params).accumulate().await.map_err(|e| bad(e.to_string()))?;
    while let Some(ev) = stream.try_next().await.map_err(|e| bad(e.to_string()))? {
        if busy.stop.load(SeqCst) {
            return err("ai_stopped", "");
        }
        if let Some(t) = ev.text_delta() {
            emit(t);
        }
    }
    let m = stream.final_message().await.map_err(|e| bad(e.to_string()))?;
    match m.stop_reason.as_ref().map(|r| r.to_string()).as_deref() {
        Some("refusal") => err("ai_refused", ""),
        Some("max_tokens") => err("ai_cut", ""),
        _ => Ok(m.text()),
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).timeout_recv_body(Some(Duration::from_secs(600))).build().into()
}

fn local(url: &str, model: &str, system: &str, turns: &[Turn], busy: &Busy, emit: &dyn Fn(&str)) -> Result<String> {
    let mut msgs = vec![json!({"role": "system", "content": system})];
    msgs.extend(turns.iter().map(|(u, t)| json!({"role": if *u { "user" } else { "assistant" }, "content": t})));
    let body = json!({"model": model, "messages": msgs, "stream": true});
    let mut r = match agent().post(&format!("{}/chat/completions", url.trim_end_matches('/'))).send_json(&body) {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(c)) => return err("ai_failed", format!("HTTP {c}")),
        Err(e) => return err("ai_offline", e),
    };
    let mut out = String::new();
    for l in std::io::BufReader::new(r.body_mut().as_reader()).lines() {
        if busy.stop.load(SeqCst) {
            return err("ai_stopped", "");
        }
        let l = l.or_else(|e| err("ai_failed", e))?;
        let Some(d) = l.strip_prefix("data:").map(str::trim) else { continue };
        if d == "[DONE]" {
            break;
        }
        if let Some(t) = serde_json::from_str::<Value>(d).ok().and_then(|v| v["choices"][0]["delta"]["content"].as_str().map(String::from)) {
            emit(&t);
            out.push_str(&t);
        }
    }
    if out.trim().is_empty() { err("ai_empty", "") } else { Ok(out) }
}

#[tauri::command]
pub async fn ai_models(st: State<'_, St>) -> Result<Vec<String>> {
    let s = st.0.settings();
    if s.ai_provider == "anthropic" {
        return Ok(vec![CLAUDE.into(), "claude-sonnet-5-6".into(), "claude-haiku-5-5".into()]);
    }
    blocking(move || {
        let mut r = agent().get(&format!("{}/models", s.ai_url.trim_end_matches('/'))).call().or_else(|e| err("ai_offline", e))?;
        let v: Value = r.body_mut().read_json().or_else(|e| err("ai_failed", e))?;
        Ok(v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(String::from)).collect())
    })
    .await
}

#[tauri::command]
pub fn ai_stop(busy: State<'_, Busy>) {
    busy.stop.store(true, SeqCst);
}

/// `code` gol = joc nou; altfel `prompt` spune ce se schimbă în listing.
#[tauri::command]
pub async fn ai_generate(app: tauri::AppHandle, st: State<'_, St>, busy: State<'_, Busy>, system: String, prompt: String, code: String) -> Result<Value> {
    if prompt.trim().is_empty() {
        return err("bad_args", "prompt");
    }
    let busy = busy.inner().clone();
    if busy.running.swap(true, SeqCst) {
        return err("ai_busy", "");
    }
    busy.stop.store(false, SeqCst);
    let r = generate(&app, st.0.settings(), &busy, &system, prompt, code).await;
    busy.running.store(false, SeqCst);
    r
}

async fn generate(app: &tauri::AppHandle, s: Settings, busy: &Busy, system: &str, prompt: String, code: String) -> Result<Value> {
    let rules = format!("{}\n{COMMON}", if system == "c64" { C64 } else { ZX });
    let first = if code.trim().is_empty() { prompt } else { format!("This is the current listing:\n```basic\n{code}\n```\nChange it as follows, and send the whole listing again:\n{prompt}") };
    let mut turns: Vec<Turn> = vec![(true, first)];
    let anthropic = s.ai_provider == "anthropic";
    let secret = if anthropic { blocking(|| Ok(key())).await? } else { None };
    if anthropic && secret.is_none() {
        return err("ai_no_key", "");
    }
    let model = if s.ai_model.is_empty() && anthropic { CLAUDE.to_string() } else { s.ai_model.clone() };
    if model.is_empty() {
        return err("ai_no_model", "");
    }
    for round in 0..3 {
        let _ = app.emit("ai", json!({"phase": if round == 0 { "write" } else { "fix" }, "round": round}));
        let h = app.clone();
        let emit = move |t: &str| {
            let _ = h.emit("ai", json!({"text": t}));
        };
        let text = match &secret {
            Some(k) => claude(k, &model, &rules, &turns, busy, &emit).await?,
            None => {
                let (url, model, rules, turns, busy) = (s.ai_url.clone(), model.clone(), rules.clone(), turns.clone(), busy.clone());
                blocking(move || local(&url, &model, &rules, &turns, &busy, &emit)).await?
            }
        };
        let code = listing(&text);
        let problems = basic::build(system, "TEST", &code).err().unwrap_or_default();
        if problems.is_empty() || round == 2 {
            return Ok(json!({"about": about(&text), "code": code, "problems": problems, "rounds": round + 1}));
        }
        let list: Vec<String> = problems.iter().take(30).map(|p| format!("- line {}: {} {}", p.line, explain(p.code), p.detail)).collect();
        turns.push((false, text));
        turns.push((true, format!("The checker found these problems. Fix them and send the whole listing again in the same form:\n{}", list.join("\n"))));
    }
    unreachable!()
}

fn explain(code: &str) -> &'static str {
    match code {
        "no_command" => "a statement must start with a command, found",
        "no_target" => "GO TO or GO SUB points to a line that does not exist:",
        "hidden_word" => "the variable name contains a BASIC keyword:",
        "open_quote" => "a string is not closed",
        "parens" => "parentheses do not match",
        "bad_escape" => "unknown control code",
        "bad_char" => "character not available on this computer:",
        "no_number" => "the line has no line number:",
        "order" => "line numbers must grow; the previous one was",
        "number_range" => "line number out of range, maximum",
        "line_long" => "the line is too long, bytes:",
        "too_long" => "the program does not fit in memory, bytes:",
        "bad_number" => "invalid number",
        _ => "the listing is empty",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_from_answers() {
        assert_eq!(listing("Un joc.\n```basic\n10 CLS\n20 RUN\n```\n"), "10 CLS\n20 RUN");
        assert_eq!(listing("10 CLS\ntext\n20 RUN"), "10 CLS\n20 RUN");
        assert_eq!(about("Un joc.\n```basic\n10 CLS\n```"), "Un joc.");
    }
}
