//! Încăperile BBS-ului: mesaje, scrisori, chat, zid, sondaje, membri, fișiere, galerie și statistici.

use super::*;
use crate::{store::Member, xmodem};
use retroteca_core::media;
use std::path::Path;

/// Panourile de mesaje. Numărul panoului este poziția plus unu; panoul 0 este avizierul.
pub const BOARDS: &[(&str, &str, &str, &str)] = &[
    ("Sala mare", "Main hall", "Orice, despre oricine, cu bun-simț.", "Anything, about anyone, with common sense."),
    ("ZX Spectrum", "ZX Spectrum", "De la 48K la Next: jocuri, casete, cod.", "From the 48K to the Next: games, tapes, code."),
    ("Commodore", "Commodore", "VIC-20, C64, Ultimate, X16 și demouri.", "VIC-20, C64, Ultimate, X16 and demos."),
    ("PC și Windows vechi", "Old PC and Windows", "De la 286 la Pentium 4, DOS și Windows.", "From the 286 to the Pentium 4, DOS and Windows."),
    ("Vând, caut, schimb", "For sale and wanted", "Calculatoare, piese, casete, manuale.", "Computers, parts, tapes, manuals."),
    ("Atelierul", "The workshop", "Ce programezi sau repari acum.", "What you are coding or repairing now."),
];

const ROOMS: [(&str, &str); 4] = [("Salon", "Lounge"), ("8 biți", "8 bits"), ("PC", "PC"), ("English", "English")];

impl Bbs<'_> {
    // ---------- Mesaje ----------

    pub(super) async fn boards(&mut self) -> G<()> {
        self.place("Mesaje", "Messages");
        let mut sel = 0;
        loop {
            let me = self.user.as_ref().map(|u| u.id);
            let rows: Vec<Row> = BOARDS
                .iter()
                .zip(1..)
                .map(|(b, i)| {
                    let new = me.map_or(0, |u| self.site.store.fresh(u, i));
                    let all = self.site.store.board_size(i);
                    Row { label: self.t.t(b.0, b.1).into(), note: if new > 0 { format!("{new} {} / {all}", self.t.t("noi", "new")) } else { all.to_string() }, hot: new > 0, more: self.t.t(b.2, b.3).into() }
                })
                .collect();
            match self.list(self.t.t("MESAJE", "MESSAGES"), 2, &rows, &mut sel, "", self.t.t("1-6 deschide  0 înapoi", "1-6 open  0 back")).await? {
                Pick::Item(i) => self.board(i as i64 + 1).await?,
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    pub(super) async fn news(&mut self) -> G<()> {
        self.place("Avizier", "Bulletins");
        self.board(0).await
    }

    async fn board(&mut self, b: i64) -> G<()> {
        let (mut stack, mut sel) = (vec![i64::MAX], 0);
        let title = if b == 0 { self.t.t("AVIZIER", "BULLETINS").to_string() } else { let x = BOARDS[b as usize - 1]; cut(self.t.t(x.0, x.1), 13).trim_end_matches('.').to_string() };
        loop {
            let v = self.site.store.msgs(b, stack[stack.len() - 1], ROWS as i64).unwrap_or_default();
            let seen = self.user.as_ref().map_or(i64::MAX, |u| self.site.store.marked(u.id, b));
            let rows: Vec<Row> = v
                .iter()
                .map(|m| {
                    let d = date(m.at);
                    Row { label: m.subject.clone(), note: if self.t.wide { format!("{} · {d}", m.author) } else { d[..5].into() }, hot: m.id > seen, more: if self.t.wide { m.body.replace('\n', " ") } else { format!("{}: {}", m.author, m.body.replace('\n', " ")) } }
                })
                .collect();
            let can = b > 0 || self.admin();
            let keys = match (can, self.t.ro) { (true, true) => "1-9 citește  S scrie  ←→ pagini  0", (true, _) => "1-9 read  W write  ←→ pages  0", (_, true) => "1-9 citește  ←→ pagini  0 înapoi", _ => "1-9 read  ←→ pages  0 back" };
            match self.list(&title, 1 + b as usize, &rows, &mut sel, self.t.t("Niciun mesaj. Scrie-l pe primul!", "No messages. Write the first one!"), keys).await? {
                Pick::Item(mut i) => loop {
                    let m = &v[i];
                    if let Some(u) = &self.user {
                        let _ = self.site.store.mark(u.id, b, m.id);
                    }
                    let mine = self.user.as_ref().is_some_and(|u| u.admin || u.name == m.author);
                    let mut keys = self.t.t("→ următorul  ", "→ next  ").to_string();
                    if can {
                        keys += self.t.t("R răspunde  ", "R reply  ");
                    }
                    if mine {
                        keys += self.t.t("X șterge  ", "X delete  ");
                    }
                    keys += "0";
                    let top = [(LIME, m.subject.clone()), (GREY, format!("{} · {}", m.author, date(m.at)))];
                    match self.read(&title, 1 + b as usize, &top, &m.body, &keys, "<>rx").await? {
                        '>' if i + 1 < v.len() => i += 1,
                        '<' if i > 0 => i -= 1,
                        'r' if can => {
                            let s = if m.subject.starts_with("Re: ") { m.subject.clone() } else { format!("Re: {}", m.subject) };
                            self.write(b, Some((&cut(&s, 60), &m.author))).await?;
                            break;
                        }
                        'x' if mine => {
                            if self.sure(self.t.t("Ștergi mesajul?", "Delete the message?")).await? {
                                let _ = self.site.store.msg_delete(m.id);
                            }
                            break;
                        }
                        '0' => {
                            sel = i;
                            break;
                        }
                        _ => {}
                    }
                },
                Pick::Key('s' | 'w') if can => {
                    self.write(b, None).await?;
                    (stack, sel) = (vec![i64::MAX], 0);
                }
                Pick::Right if v.len() == ROWS => {
                    stack.push(v[ROWS - 1].id);
                    sel = 0;
                }
                Pick::Left if stack.len() > 1 => {
                    stack.pop();
                    sel = 0;
                }
                Pick::Back => {
                    // Cine a răsfoit lista a văzut ce e nou.
                    if let (Some(u), Some(m)) = (&self.user, v.first().filter(|_| stack.len() == 1)) {
                        let _ = self.site.store.mark(u.id, b, m.id);
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
    }

    /// Subiectul și textul, scrise de utilizator. `None` = a renunțat.
    async fn compose(&mut self, title: &str, to: &str, subject: Option<&str>) -> G<Option<(String, String)>> {
        let mut p = self.head(title, 1);
        p.text(1, 5, GREY, to);
        self.foot(&mut p, self.t.t("ESC renunță", "ESC gives up"));
        let s = match subject {
            Some(s) => s.to_string(),
            None => self.t.ask_at(&p, 1, 7, self.t.t("Subiect: ", "Subject: "), 60, false).await?,
        };
        if s.is_empty() {
            return Ok(None);
        }
        p.text(1, 7, LIME, &cut(&s, p.w - 2));
        self.t.clear().await?;
        self.t.say(LIME, &format!("{s}\n")).await?;
        self.t.say(GREY, &format!("{to}\n{}\n\n", self.t.t("O linie goală încheie. ESC renunță.", "An empty line ends it. ESC gives up."))).await?;
        let body = self.t.write_up(60).await?;
        if body.is_empty() || !self.sure(self.t.t("Trimiți mesajul?", "Send the message?")).await? {
            return Ok(None);
        }
        Ok(Some((s, body)))
    }

    async fn write(&mut self, b: i64, reply: Option<(&str, &str)>) -> G<()> {
        let Some(u) = self.member().await? else { return Ok(()) };
        if self.site.store.recent_posts(u.id, 600).unwrap_or(99) >= 10 {
            return self.oops(&Error { code: "slow_down".into(), detail: String::new() }).await;
        }
        let to = reply.map(|r| format!("{} {}", self.t.t("Răspuns pentru", "Reply to"), r.1)).unwrap_or_default();
        let Some((s, body)) = self.compose(self.t.t("SCRIE", "WRITE"), &to, reply.map(|r| r.0)).await? else { return Ok(()) };
        if let Err(e) = self.site.store.post(b, u.id, &s, &body) {
            return self.oops(&e).await;
        }
        if let Some(m) = reply.and_then(|r| self.site.store.member(r.1).ok().flatten()).filter(|m| m.id != u.id) {
            self.site.hall.note(m.id, &format!("{} {}", self.name, self.t.t("ți-a răspuns la un mesaj", "replied to your message")));
        }
        Ok(())
    }

    // ---------- Scrisori ----------

    pub(super) async fn mail(&mut self) -> G<()> {
        let Some(u) = self.member().await? else { return Ok(()) };
        self.place("Poștă", "Mail");
        let (mut sent, mut stack, mut sel) = (false, vec![i64::MAX], 0);
        loop {
            let v = self.site.store.mail(u.id, sent, stack[stack.len() - 1], ROWS as i64).unwrap_or_default();
            let rows: Vec<Row> = v
                .iter()
                .map(|m| {
                    let d = date(m.at);
                    Row { label: m.subject.clone(), note: if self.t.wide { format!("{} · {d}", m.who) } else { cut(&m.who, 12) }, hot: !sent && !m.read, more: m.body.replace('\n', " ") }
                })
                .collect();
            let title = if sent { self.t.t("TRIMISE", "SENT") } else { self.t.t("POȘTA MEA", "MY MAIL") };
            match self.list(title, 0, &rows, &mut sel, self.t.t("Nicio scrisoare.", "No letters."), self.t.t("1-9 citește  S scrie  T trimise  0", "1-9 read  W write  T sent  0")).await? {
                Pick::Item(i) => {
                    let m = &v[i];
                    if !sent {
                        let _ = self.site.store.mail_read(u.id, m.id);
                    }
                    let top = [(LIME, m.subject.clone()), (GREY, format!("{} {} · {}", if sent { self.t.t("Către", "To") } else { self.t.t("De la", "From") }, m.who, date(m.at)))];
                    match self.read(title, 0, &top, &m.body, self.t.t("R răspunde  X șterge  0 înapoi", "R reply  X delete  0 back"), "rx").await? {
                        'r' => {
                            let s = if m.subject.starts_with("Re: ") { m.subject.clone() } else { format!("Re: {}", m.subject) };
                            self.letter(&m.who, Some(&cut(&s, 60))).await?;
                        }
                        'x' => {
                            let _ = self.site.store.mail_delete(u.id, m.id);
                        }
                        _ => {}
                    }
                }
                Pick::Key('s' | 'w') => {
                    let mut p = self.head(self.t.t("SCRISOARE", "LETTER"), 0);
                    p.text(1, 8, GREY, self.t.t("Lista membrilor e în meniul principal, la L.", "The member list is in the main menu, under L."));
                    let to = self.t.ask_at(&p, 1, 6, self.t.t("Către: ", "To: "), 20, false).await?;
                    if !to.is_empty() {
                        self.letter(&to, None).await?;
                    }
                }
                Pick::Key('t') => (sent, stack, sel) = (!sent, vec![i64::MAX], 0),
                Pick::Right if v.len() == ROWS => {
                    stack.push(v[ROWS - 1].id);
                    sel = 0;
                }
                Pick::Left if stack.len() > 1 => {
                    stack.pop();
                    sel = 0;
                }
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn letter(&mut self, to: &str, subject: Option<&str>) -> G<()> {
        let Some(u) = self.member().await? else { return Ok(()) };
        let Some(m) = self.site.store.member(to).ok().flatten() else {
            return self.tell(RED, self.t.t("Nu există niciun membru cu acest nume.", "There is no member with this name.")).await;
        };
        if self.limited("mail", 15).await? {
            return Ok(());
        }
        let Some((s, body)) = self.compose(self.t.t("SCRISOARE", "LETTER"), &format!("{} {}", self.t.t("Către", "To"), m.name), subject).await? else { return Ok(()) };
        match self.site.store.mail_send(u.id, m.id, &s, &body) {
            Ok(()) => {
                self.site.hall.note(m.id, &format!("{} {}", self.t.t("Scrisoare nouă de la", "New letter from"), self.name));
                self.tell(LIME, self.t.t("Scrisoarea a plecat.", "The letter is on its way.")).await
            }
            Err(e) => self.oops(&e).await,
        }
    }

    pub(super) async fn host(&mut self) -> G<()> {
        let hosts = self.site.hosts();
        let Some(h) = hosts.into_iter().find(|h| self.site.store.member(h).ok().flatten().is_some()) else {
            return self.tell(ORANGE, self.t.t("Gazda nu și-a făcut încă un cont aici. Lasă un mesaj în Sala mare.", "The host has no account here yet. Leave a message in the Main hall.")).await;
        };
        self.letter(&h, None).await
    }

    // ---------- Zidul ----------

    pub(super) async fn wall(&mut self) -> G<()> {
        self.place("Zid", "Wall");
        loop {
            let mut p = self.head(self.t.t("ZIDUL", "THE WALL"), 3);
            let w = p.w;
            let v = self.site.store.wall(if self.t.wide { 17 } else { 8 }).unwrap_or_default();
            if v.is_empty() {
                p.mid(10, GREY, self.t.t("Zidul e gol. Lasă prima urmă!", "The wall is empty. Leave the first mark!"));
            }
            for (i, (_, who, text, c)) in v.iter().enumerate() {
                if self.t.wide {
                    p.right(5 + i, DARK, &cut(who, 16));
                    p.text(1, 5 + i, C::from(*c), &cut(text, w - 20));
                } else {
                    p.text(1, 5 + i * 2, C::from(*c), &cut(text, w - 2));
                    p.right(6 + i * 2, DARK, &format!("- {who}"));
                }
            }
            let keys = if self.admin() { self.t.t("S scrie  X șterge ultimul  0 înapoi", "W write  X delete the last  0 back") } else { self.t.t("S scrie pe zid  0 înapoi", "W write on the wall  0 back") };
            self.foot(&mut p, keys);
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Char('s' | 'S' | 'w' | 'W') => {
                    let Some(u) = self.member().await? else { continue };
                    if self.limited("wall", 5).await? {
                        continue;
                    }
                    let s = self.t.ask_at(&p, 1, 22, "> ", 60, false).await?;
                    if !s.is_empty() {
                        let c = [YELLOW, LIME, CYAN, PINK, ORANGE, SKY, WHITE][(now() % 7) as usize];
                        let _ = self.site.store.wall_add(u.id, &s, c as u8);
                    }
                }
                Key::Char('x' | 'X') if self.admin() => {
                    if let Some(x) = v.first() {
                        let _ = self.site.store.wall_delete(x.0);
                    }
                }
                Key::Char('0') | Key::Esc | Key::Enter => return Ok(()),
                _ => {}
            }
        }
    }

    // ---------- Sondaje ----------

    pub(super) async fn polls(&mut self) -> G<()> {
        self.place("Sondaje", "Polls");
        let (mut stack, mut sel) = (vec![i64::MAX], 0);
        loop {
            let me = self.user.as_ref().map_or(0, |u| u.id);
            let v = self.site.store.polls(me, stack[stack.len() - 1], ROWS as i64).unwrap_or_default();
            let rows: Vec<Row> = v
                .iter()
                .map(|x| Row { label: x.question.clone(), note: format!("{} {}", x.votes.iter().sum::<u64>(), self.t.t("voturi", "votes")), hot: me > 0 && x.mine.is_none(), more: x.options.join("  ·  ") })
                .collect();
            match self.list(self.t.t("SONDAJE", "POLLS"), 4, &rows, &mut sel, self.t.t("Niciun sondaj. Întreabă ceva!", "No polls. Ask something!"), self.t.t("1-9 deschide  S sondaj nou  0", "1-9 open  N new poll  0")).await? {
                Pick::Item(i) => self.poll(v[i].id).await?,
                Pick::Key('s' | 'n') => self.new_poll().await?,
                Pick::Right if v.len() == ROWS => stack.push(v[ROWS - 1].id),
                Pick::Left if stack.len() > 1 => {
                    stack.pop();
                }
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn poll(&mut self, id: i64) -> G<()> {
        loop {
            let me = self.user.as_ref().map_or(0, |u| u.id);
            let Some(x) = self.site.store.polls(me, id + 1, 1).ok().and_then(|mut v| v.pop()).filter(|x| x.id == id) else { return Ok(()) };
            let mut p = self.head(self.t.t("SONDAJ", "POLL"), 4);
            let w = p.w;
            for (i, l) in wrap(&x.question, w - 2).iter().take(2).enumerate() {
                p.text(1, 5 + i, WHITE, l);
            }
            let all: u64 = x.votes.iter().sum();
            for (i, (o, n)) in x.options.iter().zip(&x.votes).enumerate() {
                let (y, c) = (8 + i * 2, art::RAINBOW[i % 6]);
                p.text(1, y, YELLOW, &format!("{}", i + 1));
                p.text(3, y, if x.mine == Some(i) { LIME } else { WHITE }, &cut(o, w - 14));
                p.right(y, GREY, &format!("{n} · {}%", (n * 100).checked_div(all).unwrap_or(0)));
                p.meter(3, y + 1, w - 5, c, *n, all);
            }
            p.text(1, 21, DARK, &format!("{} {} · {all} {}", self.t.t("de", "by"), x.author, self.t.t("voturi", "votes")));
            let can_drop = self.user.as_ref().is_some_and(|u| u.admin || u.name == x.author);
            let mut keys = if x.mine.is_none() { self.t.t("Apasă numărul ca să votezi  ", "Press the number to vote  ") } else { self.t.t("Ai votat  ", "You voted  ") }.to_string();
            if can_drop {
                keys += self.t.t("X șterge  ", "X delete  ");
            }
            self.foot(&mut p, &(keys + "0"));
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Char(c @ '1'..='9') if x.mine.is_none() && (c as usize) < 49 + x.options.len() => {
                    if let Some(u) = self.member().await? {
                        let _ = self.site.store.vote(x.id, u.id, c as usize - 49);
                    }
                }
                Key::Char('x' | 'X') if can_drop => {
                    if self.sure(self.t.t("Ștergi sondajul?", "Delete the poll?")).await? {
                        let _ = self.site.store.poll_delete(x.id);
                    }
                }
                Key::Char('0') | Key::Esc | Key::Enter => return Ok(()),
                _ => {}
            }
        }
    }

    async fn new_poll(&mut self) -> G<()> {
        let Some(u) = self.member().await? else { return Ok(()) };
        if self.limited("poll", 2).await? {
            return Ok(());
        }
        let mut p = self.head(self.t.t("SONDAJ NOU", "NEW POLL"), 4);
        p.text(1, 15, GREY, self.t.t("ENTER pe un răspuns gol încheie lista.", "ENTER on an empty answer ends the list."));
        let q = self.t.ask_at(&p, 1, 6, self.t.t("Întrebarea: ", "Question: "), 64, false).await?;
        if q.is_empty() {
            return Ok(());
        }
        p.text(1, 6, WHITE, &q);
        let mut o: Vec<String> = vec![];
        while o.len() < 6 {
            let a = self.t.ask_at(&p, 1, 8 + o.len(), &format!("{}. ", o.len() + 1), 40, false).await?;
            if a.is_empty() {
                break;
            }
            p.text(1, 8 + o.len(), LIME, &format!("{}. {a}", o.len() + 1));
            o.push(a);
        }
        if o.len() < 2 {
            return self.tell(ORANGE, self.t.t("Un sondaj are nevoie de cel puțin două răspunsuri.", "A poll needs at least two answers.")).await;
        }
        match self.site.store.poll_add(u.id, &q, &o) {
            Ok(()) => Ok(()),
            Err(e) => self.oops(&e).await,
        }
    }

    // ---------- Membrii ----------

    pub(super) async fn members(&mut self) -> G<()> {
        self.place("Membri", "Members");
        let (mut stack, mut sel) = (vec![String::new()], 0);
        loop {
            let v = self.site.store.members(&stack[stack.len() - 1], ROWS as i64).unwrap_or_default();
            let here: Vec<Option<i64>> = lock(&self.site.hall.here).values().map(|h| h.user).collect();
            let rows: Vec<Row> = v
                .iter()
                .map(|m| {
                    let on = here.contains(&Some(m.id));
                    Row { label: m.name.clone(), note: if on { self.t.t("aici", "here").into() } else if m.seen > 0 { date(m.seen) } else { "-".into() }, hot: on, more: [m.computer.as_str(), m.about.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ") }
                })
                .collect();
            match self.list(self.t.t("MEMBRI", "MEMBERS"), 1, &rows, &mut sel, self.t.t("Nimeni mai departe.", "Nobody further on."), self.t.t("1-9 fișa  C caută  ←→ pagini  0", "1-9 card  F find  ←→ pages  0")).await? {
                Pick::Item(i) => self.card(v[i].clone()).await?,
                Pick::Key('c' | 'f') => {
                    let p = self.head(self.t.t("MEMBRI", "MEMBERS"), 1);
                    let n = self.t.ask_at(&p, 1, 6, self.t.t("Numele sau începutul lui: ", "The name or its start: "), 20, false).await?;
                    // „an” duce chiar la primul nume care începe așa.
                    if let Some(last) = n.chars().last().filter(char::is_ascii) {
                        let before = char::from((last as u8).saturating_sub(1));
                        stack.push(format!("{}{before}~", &n[..n.len() - 1]));
                        sel = 0;
                    }
                }
                Pick::Right if v.len() == ROWS => {
                    stack.push(v[ROWS - 1].name.clone());
                    sel = 0;
                }
                Pick::Left if stack.len() > 1 => {
                    stack.pop();
                    sel = 0;
                }
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn card(&mut self, m: Member) -> G<()> {
        let mut banned = m.banned;
        loop {
            let mut p = self.head(&cut(&m.name, 13), 2);
            let w = p.w;
            p.text(1, 5, WHITE, &m.name);
            if banned {
                p.right(5, RED, self.t.t("suspendat", "suspended"));
            }
            let f = [
                (self.t.t("Calculator", "Computer"), if m.computer.is_empty() { "-".into() } else { m.computer.clone() }),
                (self.t.t("Membru din", "Member since"), date(m.created)),
                (self.t.t("Ultima vizită", "Last call"), if m.seen > 0 { date(m.seen) } else { "-".into() }),
                (self.t.t("Vizite", "Calls"), m.calls.to_string()),
                (self.t.t("Mesaje", "Messages"), m.posts.to_string()),
            ];
            for (i, (k, v)) in f.iter().enumerate() {
                p.text(1, 7 + i, GREY, k);
                p.text(16, 7 + i, WHITE, &cut(v, w - 17));
            }
            for (i, l) in wrap(&m.about, w - 2).iter().take(3).enumerate() {
                p.text(1, 13 + i, CYAN, l);
            }
            let best: Vec<String> = games::LIST.iter().filter_map(|g| self.site.store.scores(g.id, 100).ok()?.into_iter().position(|s| s.0 == m.name).map(|i| format!("{} #{}", self.t.t(g.ro, g.en), i + 1))).collect();
            for (i, l) in wrap(&best.join("  ·  "), w - 2).iter().take(3).enumerate() {
                p.text(1, 17 + i, YELLOW, l);
            }
            let admin = self.admin() && !self.site.admin(&m.name);
            let mut keys = self.t.t("S scrie-i  ", "W write to them  ").to_string();
            if admin {
                keys += if banned { self.t.t("X ridică suspendarea  ", "X lift the ban  ") } else { self.t.t("X suspendă  ", "X suspend  ") };
            }
            self.foot(&mut p, &(keys + "0"));
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Char('s' | 'S' | 'w' | 'W') => self.letter(&m.name, None).await?,
                Key::Char('x' | 'X') if admin && self.site.store.ban(m.id, !banned).is_ok() => {
                    banned = !banned;
                    if banned {
                        self.site.hall.kick(m.id);
                    }
                }
                Key::Char('0') | Key::Esc | Key::Enter => return Ok(()),
                _ => {}
            }
        }
    }

    /// Profilul, codul, limba și felul ecranului.
    pub(super) async fn me(&mut self) -> G<()> {
        self.place("Setări", "Settings");
        let mut sel = 0;
        loop {
            let m = self.site.store.member(&self.name).ok().flatten().filter(|_| self.user.is_some());
            let p = self.head(self.t.t("SETĂRI", "SETTINGS"), 3);
            let mut o = vec![
                ('1', format!("{}: {}", self.t.t("Limba", "Language"), self.t.t("română", "English"))),
                ('2', format!("{}: {}", self.t.t("Coloane", "Columns"), if self.t.wide { 80 } else { 40 })),
            ];
            if !self.t.pet() {
                o.push(('3', format!("{}: {}", self.t.t("Caractere", "Characters"), if self.t.kind == Kind::Cp437 { "CP437" } else { "UTF-8" })));
            }
            if let Some(m) = &m {
                o.push(('4', format!("{}: {}", self.t.t("Calculatorul meu", "My computer"), m.computer)));
                o.push(('5', format!("{}: {}", self.t.t("Despre mine", "About me"), m.about)));
                o.push(('6', self.t.t("Schimbă codul BBS", "Change the BBS code").into()));
            }
            o.push(('0', self.t.t("Înapoi", "Back").into()));
            let items: Vec<Item> = o.iter().enumerate().map(|(i, (k, l))| Item { key: *k, label: l.clone(), x: 1, y: 6 + i * 2, w: p.w - 2 }).collect();
            let k = match self.pick(&p, &items, &mut sel, None).await? {
                Pick::Item(i) => items[i].key,
                Pick::Back => return Ok(()),
                _ => continue,
            };
            match (k, &m) {
                ('1', _) => self.t.ro = !self.t.ro,
                ('2', _) if !self.t.pet() => self.t.wide = !self.t.wide,
                ('3', _) => {
                    self.t.kind = if self.t.kind == Kind::Cp437 { Kind::Utf8 } else { Kind::Cp437 };
                    self.t.stale();
                }
                ('4', Some(m)) => {
                    let s = self.t.ask_at(&p, 1, 20, self.t.t("Calculatorul meu: ", "My computer: "), 40, false).await?;
                    let _ = self.site.store.set_about(m.id, &m.about, &s);
                }
                ('5', Some(m)) => {
                    let s = self.t.ask_at(&p, 1, 20, self.t.t("Despre mine: ", "About me: "), 60, false).await?;
                    let _ = self.site.store.set_about(m.id, &s, &m.computer);
                }
                ('6', Some(m)) => {
                    let old = self.t.ask_at(&p, 1, 19, self.t.t("Codul de acum: ", "Current code: "), 40, true).await?;
                    if let Err(e) = self.site.check(self.ip, &self.name.clone(), &old, true).await {
                        self.oops(&e).await?;
                        continue;
                    }
                    let a = self.t.ask_at(&p, 1, 20, self.t.t("Codul nou (minim 8): ", "New code (min 8): "), 40, true).await?;
                    let b = self.t.ask_at(&p, 1, 21, self.t.t("Încă o dată: ", "Once more: "), 40, true).await?;
                    if a != b || a.chars().count() < 8 {
                        self.tell(RED, self.t.t("Codurile diferă sau sunt prea scurte.", "The codes differ or are too short.")).await?;
                        continue;
                    }
                    let r = match self.site.hash(&a).await {
                        Ok(h) => self.site.store.set_code(m.id, &h),
                        Err(e) => Err(e),
                    };
                    match r {
                        Ok(()) => self.tell(LIME, self.t.t("Codul a fost schimbat.", "The code was changed.")).await?,
                        Err(e) => self.oops(&e).await?,
                    }
                }
                ('0', _) => return Ok(()),
                _ => {}
            }
        }
    }

    // ---------- Cine, când, cât ----------

    pub(super) async fn online(&mut self) -> G<()> {
        self.place("Cine e aici", "Who is on");
        loop {
            let mut p = self.head(self.t.t("CINE E AICI", "WHO IS ON"), 1);
            let v: Vec<(u64, Here)> = lock(&self.site.hall.here).iter().map(|(k, h)| (*k, h.clone())).collect();
            for (i, (s, h)) in v.iter().take(16).enumerate() {
                let y = 5 + i;
                p.text(1, y, if *s == self.seat { LIME } else { WHITE }, &cut(&h.name, 16));
                p.text(18, y, CYAN, &cut(self.t.t(h.place.0, h.place.1), if self.t.wide { 24 } else { 12 }));
                if self.t.wide {
                    p.text(44, y, GREY, h.via);
                }
                p.right(y, GREY, &format!("{} min", (now() - h.since) / 60));
            }
            self.foot(&mut p, self.t.t("C cheamă în chat  0 înapoi", "C call to chat  0 back"));
            self.t.show(&p).await?;
            match self.t.key_in(Duration::from_secs(4)).await? {
                Some(Key::Char('c' | 'C')) => {
                    let n = self.t.ask_at(&p, 1, 22, self.t.t("Pe cine chemi? ", "Whom do you call? "), 20, false).await?;
                    let lines: Vec<u64> = v.iter().filter(|x| x.1.name.eq_ignore_ascii_case(&n) && x.0 != self.seat).map(|x| x.0).collect();
                    if !lines.is_empty() {
                        if self.site.allow(&format!("call|{}", self.ip), 10) {
                            for s in lines {
                                self.site.hall.note_line(s, &format!("{} {}", self.name, self.t.t("te cheamă în chat (C)", "calls you to chat (C)")));
                            }
                        }
                        return self.chat().await;
                    }
                }
                Some(Key::Char('0') | Key::Esc | Key::Enter) => return Ok(()),
                _ => {}
            }
        }
    }

    pub(super) async fn callers(&mut self) -> G<()> {
        let mut p = self.head(self.t.t("VIZITATORI", "CALLERS"), 2);
        let v: Vec<_> = lock(&self.site.hall.last).iter().cloned().collect();
        for (i, (n, via, at)) in v.iter().enumerate() {
            p.text(1, 6 + i, WHITE, n);
            p.text(24, 6 + i, GREY, via);
            p.right(6 + i, GREY, &date(*at)[..5]);
        }
        self.foot(&mut p, self.t.t("Orice tastă duce înapoi", "Any key goes back"));
        self.t.show(&p).await?;
        self.t.key().await.map(|_| ())
    }

    pub(super) async fn stats(&mut self) -> G<()> {
        self.place("Statistici", "Statistics");
        let s = self.site.clone();
        let [posts, mail, played, polls] = s.store.totals();
        let mut p = self.head(self.t.t("STATISTICI", "STATISTICS"), 3);
        let today = now() / 86400;
        let f = [
            (self.t.t("Vizite", "Calls"), s.store.counted("calls")),
            (self.t.t("Astăzi", "Today"), s.store.counted(&format!("day|{today}"))),
            (self.t.t("Membri", "Members"), s.store.users().unwrap_or(0)),
            (self.t.t("Mesaje", "Messages"), posts),
            (self.t.t("Scrisori", "Letters"), mail),
            (self.t.t("Jocuri jucate", "Games played"), played),
            (self.t.t("Sondaje", "Polls"), polls),
            (self.t.t("Fișiere", "Files"), s.catalog.items.len() as u64),
        ];
        for (i, (k, v)) in f.iter().enumerate() {
            let x = 1 + i / 4 * (p.w / 2);
            p.text(x, 5 + i % 4, GREY, k);
            p.text(x + 14, 5 + i % 4, WHITE, &format!("{v:>5}"));
        }
        // Orele vizitelor, pe douăzeci și patru de coloane.
        let hours: Vec<u64> = (0..24).map(|h| s.store.counted(&format!("hour|{h}"))).collect();
        let (max, step) = (hours.iter().max().copied().unwrap_or(0).max(1), if self.t.wide { 3 } else { 1 });
        let x0 = if self.t.wide { 4 } else { 7 };
        p.text(1, 10, SILVER, self.t.t("Vizite pe ore (UTC)", "Calls by hour (UTC)"));
        for (h, n) in hours.iter().enumerate() {
            let half = (n * 14).div_ceil(max) as usize;
            for k in 0..half.div_ceil(2) {
                let ch = if k == half / 2 { '▄' } else { '█' };
                p.fill(x0 + h * step, 17 - k, step.min(2), 1, ch, [SKY, CYAN, LIME, YELLOW, ORANGE, RED, RED][k], BLACK);
            }
            if h % 6 == 0 {
                p.text(x0 + h * step, 18, GREY, &h.to_string());
            }
        }
        let top = s.store.talkers(3).unwrap_or_default();
        p.text(1, 20, SILVER, self.t.t("Cei mai vorbăreți", "Most talkative"));
        p.text(1, 21, YELLOW, &cut(&top.iter().map(|(n, k)| format!("{n} ({k})")).collect::<Vec<_>>().join("  "), p.w - 2));
        self.foot(&mut p, self.t.t("Orice tastă duce înapoi", "Any key goes back"));
        self.t.show(&p).await?;
        self.t.key().await.map(|_| ())
    }

    pub(super) async fn help(&mut self) -> G<()> {
        let s = self.t.t(
            "Commodore 64 cu Ultimate sau cu modem WiFi: deschide un terminal (CCGMS, UltimateTerm), alege modul color, 40 de coloane, și sună cu ATDT adresa:port. La întrebare apasă DEL.\n\nPC cu MS-DOS: un client telnet cu ANSI, de pildă cel din mTCP, pe 80 de coloane. Apasă ENTER.\n\nWindows 95 - XP: SyncTERM sau NetRunner arată toate culorile. Merge și telnet-ul din Windows, mai simplu.\n\nxterm sau alt terminal de azi: telnet adresa port, apoi ENTER.\n\nBrowser: pagina BBS de pe site, cu maus și toate culorile.\n\nÎn meniuri mergi cu săgețile și ENTER, sau apeși direct litera galbenă. 0 și ESC duc înapoi. 1-5 deschid știrile, revista, recenziile și jocurile de pe retrolab.ro, iar 6 deschide anunțul din josul meniului.",
            "Commodore 64 with an Ultimate or a WiFi modem: open a terminal (CCGMS, UltimateTerm), choose colour mode, 40 columns, and dial with ATDT address:port. When asked, press DEL.\n\nPC with MS-DOS: a telnet client with ANSI, such as the one in mTCP, in 80 columns. Press ENTER.\n\nWindows 95 - XP: SyncTERM or NetRunner show every colour. The telnet in Windows works too, more plainly.\n\nxterm or another terminal of today: telnet address port, then ENTER.\n\nBrowser: the BBS page on the site, with mouse and full colour.\n\nIn menus use the arrows and ENTER, or press the yellow letter. 0 and ESC go back. 1-5 open the news, magazine, reviews and games from retrolab.ro, and 6 opens the notice under the menu.",
        );
        self.read(self.t.t("AJUTOR", "HELP"), 2, &[], s, self.t.t("0 înapoi", "0 back"), "").await.map(|_| ())
    }

    // ---------- Galeria ----------

    pub(super) async fn gallery(&mut self) -> G<()> {
        self.place("Galerie", "Gallery");
        let mut sel = 0;
        loop {
            let mut rows: Vec<Row> = art::SCENES.iter().map(|s| Row { label: self.t.t(s.0, s.1).into(), ..Row::default() }).collect();
            let moving = self.t.t("în mișcare", "moving");
            rows.push(Row { label: self.t.t("Zbor printre stele", "Flight through the stars").into(), note: moving.into(), ..Row::default() });
            rows.push(Row { label: self.t.t("Focul din vatră", "The hearth fire").into(), note: moving.into(), ..Row::default() });
            match self.list(self.t.t("GALERIE", "GALLERY"), 3, &rows, &mut sel, "", self.t.t("1-8 privește  0 înapoi", "1-8 look  0 back")).await? {
                Pick::Item(mut i) => loop {
                    let n = art::SCENES.len();
                    if i >= n {
                        self.moving(i - n).await?;
                        break;
                    }
                    let mut p = self.t.page();
                    let d = p.dots();
                    p.pix(0, 0, &art::scene(i, d, 44, p.rich));
                    self.foot(&mut p, &format!("{}  ←→", self.t.t(art::SCENES[i].0, art::SCENES[i].1)));
                    self.t.show(&p).await?;
                    match self.t.key().await? {
                        Key::Right | Key::Down => i = (i + 1) % n,
                        Key::Left | Key::Up => i = (i + n - 1) % n,
                        _ => {
                            sel = i;
                            break;
                        }
                    }
                },
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn moving(&mut self, what: usize) -> G<()> {
        let mut p = self.t.page();
        let w = p.dots();
        let (mut stars, mut fire) = (art::Stars::new(), art::Fire::new(w, 44));
        self.foot(&mut p, self.t.t("Orice tastă oprește", "Any key stops"));
        // Un Commodore scrie mai încet. Oricum, totul se oprește singur după un minut.
        let pause = Duration::from_millis(match (self.t.pet(), what) { (true, 0) => 220, (true, _) => 600, (_, 0) => 110, _ => 170 });
        for _ in 0..400 {
            p.pix(0, 0, &if what == 0 { stars.frame(w, 44) } else { fire.frame(44) });
            self.t.show(&p).await?;
            if self.t.key_in(pause).await?.is_some() {
                break;
            }
        }
        Ok(())
    }

    // ---------- Fișiere ----------

    pub(super) async fn files(&mut self) -> G<()> {
        self.place("Fișiere", "Files");
        let site = self.site.clone();
        let (items, mut from, mut sel) = (&site.catalog.items, 0, 0);
        loop {
            let page: Vec<_> = items.iter().skip(from).take(ROWS).collect();
            let lang = self.t.t("ro", "en");
            let about = |x: &crate::catalog::Item| x.about.get(lang).or_else(|| x.about.values().next()).cloned().unwrap_or_default();
            let rows: Vec<Row> = page.iter().map(|x| Row { label: x.name.clone(), note: if self.t.wide { format!("{} · {}", x.author, x.machine) } else { x.machine.clone() }, hot: false, more: about(x) }).collect();
            match self.list(self.t.t("FIȘIERE", "FILES"), 0, &rows, &mut sel, self.t.t("Colecția e goală.", "The collection is empty."), self.t.t("1-9 deschide  ←→ pagini  0", "1-9 open  ←→ pages  0")).await? {
                Pick::Item(i) => {
                    let x = page[i];
                    let top = [(LIME, x.name.clone()), (GREY, format!("{} · {} · {}", x.author, x.machine, x.license))];
                    if self.read(self.t.t("FIȘIER", "FILE"), 0, &top, &about(x), self.t.t("D descarcă prin XMODEM  0 înapoi", "D download by XMODEM  0 back"), "d").await? == 'd' {
                        let t = site.catalog.title(x);
                        let cache = site.data.join("cache").join("unpack").join(&t.id);
                        match media::for_player(Path::new(&t.path), &cache) {
                            Ok((name, data)) => self.send(&name, &data).await?,
                            Err(e) => self.oops(&e).await?,
                        }
                    }
                }
                Pick::Right if from + ROWS < items.len() => (from, sel) = (from + ROWS, 0),
                Pick::Left if from > 0 => (from, sel) = (from - ROWS, 0),
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn send(&mut self, name: &str, data: &[u8]) -> G<()> {
        self.t.clear().await?;
        self.t.say(YELLOW, &format!("{name}, {} {}\n", data.len(), self.t.t("octeți.\nPornește primirea XMODEM în terminal.", "bytes.\nStart the XMODEM download in your terminal."))).await?;
        let ok = self.xmodem(data).await;
        self.t.idle = IDLE;
        let ok = ok?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.t.say(if ok { LIME } else { RED }, if ok { self.t.t("\nFișier trimis.\n", "\nFile sent.\n") } else { self.t.t("\nTransfer oprit.\n", "\nTransfer stopped.\n") }).await?;
        if ok {
            let _ = self.site.store.count("sent");
        }
        self.t.pause().await
    }

    /// Așteaptă un octet cel mult `secs`; `None` = liniște.
    async fn wait(&mut self, secs: u64) -> G<Option<u8>> {
        match timeout(Duration::from_secs(secs), self.t.clean()).await {
            Ok(r) => r.map(Some),
            Err(_) => Ok(None),
        }
    }

    async fn xmodem(&mut self, data: &[u8]) -> G<bool> {
        let mut crc = None;
        for _ in 0..60 {
            match self.wait(1).await? {
                Some(b'C') => crc = Some(true),
                Some(xmodem::NAK) => crc = Some(false),
                Some(xmodem::CAN) => return Ok(false),
                _ => {}
            }
            if crc.is_some() {
                break;
            }
        }
        let Some(crc) = crc else { return Ok(false) };
        let esc = self.t.telnet;
        // Un client telnet adevărat dublează octetul 255.
        let wire = |b: Vec<u8>| if esc { b.into_iter().flat_map(|x| if x == 255 { vec![255, 255] } else { vec![x] }).collect() } else { b };
        let (mut n, mut bad) = (0, 0);
        loop {
            let b = xmodem::block(data, n, crc);
            let end = b.is_none();
            self.t.raw(wire(b.unwrap_or_else(|| vec![xmodem::EOT]))).await?;
            let r = loop {
                match self.wait(10).await? {
                    Some(r @ (xmodem::ACK | xmodem::NAK | xmodem::CAN)) => break r,
                    Some(_) => {}
                    None => break xmodem::NAK,
                }
            };
            match r {
                xmodem::ACK if end => return Ok(true),
                xmodem::ACK => (n, bad) = (n + 1, 0),
                xmodem::CAN => return Ok(false),
                _ => bad += 1,
            }
            if bad > 10 {
                self.t.raw(vec![xmodem::CAN; 3]).await?;
                return Ok(false);
            }
        }
    }

    // ---------- Chat ----------

    pub(super) async fn chat(&mut self) -> G<()> {
        let mut room = 0;
        loop {
            self.place("Chat", "Chat");
            match self.room(room).await? {
                Some(r) => room = r,
                None => return Ok(()),
            }
        }
    }

    /// O cameră de chat. Întoarce camera în care vrea să treacă, sau `None` la ieșire.
    async fn room(&mut self, room: usize) -> G<Option<usize>> {
        let n = ROOMS[room];
        self.t.clear().await?;
        self.t.say(ORANGE, &format!("── {} ──\n", self.t.t(n.0, n.1))).await?;
        let help = self.t.t("/q ieși  /cine  /cam 1-4  /eu face ceva\n/p nume șoaptă  /? ajutor\n\n", "/q quit  /who  /room 1-4  /me does it\n/p name whisper  /? help\n\n");
        self.t.say(GREY, help).await?;
        let old: Vec<Say> = lock(&self.site.hall.talk).iter().filter(|m| m.room == room).cloned().collect();
        for m in old.iter().skip(old.len().saturating_sub(8)) {
            let l = if m.act { format!("* {} {}", m.name, m.text) } else { format!("{}: {}", m.name, m.text) };
            for l in wrap(&l, self.t.width()) {
                self.t.say(DARK, &format!("{l}\n")).await?;
            }
        }
        let mut rx = self.site.hall.chat.subscribe();
        let tx = self.site.hall.chat.clone();
        let (seat, name) = (self.seat, self.name.clone());
        let msg = |text: &str, act: bool, to: Option<String>| Say { room, from: seat, name: name.clone(), text: text.to_string(), to, act };
        let _ = tx.send(msg(self.t.t("a intrat", "joined"), true, None));
        let (mut s, mut sent) = (String::new(), VecDeque::<std::time::Instant>::new());
        let r = loop {
            tokio::select! {
                k = self.t.ready(IDLE) => {
                    match k {
                        Err(e) => break Err(e),
                        Ok(false) => break Err(Gone),
                        Ok(true) => {}
                    }
                    match self.t.key_in(Duration::ZERO).await? {
                        Some(Key::Esc) => break Ok(None),
                        Some(Key::Enter) => {
                            let l = std::mem::take(&mut s);
                            self.t.rub(l.chars().count()).await?;
                            let l = l.trim();
                            let (cmd, rest) = l.split_once(' ').unwrap_or((l, ""));
                            match cmd.to_lowercase().as_str() {
                                "" => {}
                                "/q" | "/quit" | "0" => break Ok(None),
                                "/cine" | "/who" => {
                                    let v: Vec<String> = lock(&self.site.hall.here).values().filter(|h| h.place.1 == "Chat").map(|h| h.name.clone()).collect();
                                    self.t.say(CYAN, &format!("{}\n", v.join(", "))).await?;
                                }
                                "/cam" | "/room" => match rest.trim().parse::<usize>() {
                                    Ok(n @ 1..=4) => break Ok(Some(n - 1)),
                                    _ => {
                                        let l: Vec<String> = ROOMS.iter().enumerate().map(|(i, r)| format!("{} {}", i + 1, self.t.t(r.0, r.1))).collect();
                                        self.t.say(CYAN, &format!("{}\n", l.join("  "))).await?;
                                    }
                                },
                                "/?" | "/help" | "/ajutor" => self.t.say(GREY, help).await?,
                                _ => {
                                    sent.retain(|t| t.elapsed() < Duration::from_secs(10));
                                    if sent.len() >= 8 {
                                        continue;
                                    }
                                    sent.push_back(std::time::Instant::now());
                                    let whisper = ["/p", "/msg"].contains(&cmd);
                                    let act = ["/eu", "/me"].contains(&cmd) && !rest.is_empty();
                                    if !whisper {
                                        let mut q = lock(&self.site.hall.talk);
                                        q.push_back(msg(if act { rest } else { l }, act, None));
                                        if q.len() > 200 {
                                            q.pop_front();
                                        }
                                    }
                                    let _ = if act {
                                        tx.send(msg(rest, true, None))
                                    } else if whisper {
                                        let (who, text) = rest.split_once(' ').unwrap_or((rest, ""));
                                        let lines: Vec<(u64, Here)> = lock(&self.site.hall.here).iter().filter(|h| h.1.name.eq_ignore_ascii_case(who)).map(|h| (*h.0, h.1.clone())).collect();
                                        match lines.first() {
                                            Some((_, h)) if !text.is_empty() => {
                                                // Cine nu e în chat vede șoapta în meniu.
                                                for (s, _) in lines.iter().filter(|l| l.1.place.1 != "Chat") {
                                                    self.site.hall.note_line(*s, &format!("{name}: {text}"));
                                                }
                                                tx.send(msg(text, false, Some(h.name.clone())))
                                            }
                                            _ => {
                                                self.t.say(RED, self.t.t("Nu e nimeni cu acest nume.\n", "Nobody here has this name.\n")).await?;
                                                continue;
                                            }
                                        }
                                    } else {
                                        tx.send(msg(l, false, None))
                                    };
                                }
                            }
                        }
                        Some(Key::Del) => if s.pop().is_some() { self.t.rub(1).await?; },
                        Some(Key::Char(c)) => if s.chars().count() < self.t.width() - 2 {
                            s.push(c);
                            self.t.say(WHITE, &c.to_string()).await?;
                        },
                        _ => {}
                    }
                },
                m = rx.recv() => if let Ok(m) = m {
                    let mine = m.from == seat;
                    if !(mine || m.to.as_ref().map_or(m.room == room, |t| *t == name)) {
                        continue;
                    }
                    self.t.rub(s.chars().count()).await?;
                    let (c, l) = match (m.act, &m.to) {
                        (true, _) => (GREY, format!("* {} {}", m.name, m.text)),
                        (_, Some(to)) => (PINK, format!("{} {}: {}", if mine { "→" } else { "←" }, if mine { to } else { &m.name }, m.text)),
                        // Fiecare vorbitor are culoarea lui.
                        _ => (if mine { LIME } else { [YELLOW, CYAN, ORANGE, SKY, PINK, SILVER][(m.from % 6) as usize] }, format!("{}: {}", m.name, m.text)),
                    };
                    for l in wrap(&l, self.t.width()) {
                        self.t.say(c, &format!("{l}\n")).await?;
                    }
                    self.t.say(WHITE, &s).await?;
                },
            }
        };
        let _ = tx.send(msg(self.t.t("a plecat", "left"), true, None));
        // Ce a fost citit în chat nu mai apare și în meniu.
        lock(&self.site.hall.notes).remove(&seat);
        r
    }
}
