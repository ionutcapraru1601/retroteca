//! Ce vine singur de pe retrolab.ro: știri, știri din lume, recenziile fondatorilor, revista
//! și reclamele la jocurile programART. Totul cu poze, desenate din caractere.

use super::*;
use crate::feed::{Data, Game, Story};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shelf {
    News,
    World,
    Reviews,
}

/// Ce se arată în banda de jos a meniului.
#[derive(Clone, PartialEq)]
pub(super) enum To {
    Story(Shelf, usize),
    Magazine,
    Game(usize),
    Wall,
}

pub(super) struct Slide {
    pub tag: &'static str,
    pub color: C,
    pub title: String,
    pub text: String,
    pub img: Option<String>,
    pub to: To,
}

/// Porecla dintre ghilimele; fără ea, numele întreg.
fn nick(by: &str) -> &str {
    let by = by.split(" · ").next().unwrap_or(by);
    let q = |c: char| "„”“\"".contains(c);
    match by.find(q) {
        Some(a) => by[a..].trim_start_matches(q).split(q).next().unwrap_or(by),
        None => by.strip_prefix("de ").or_else(|| by.strip_prefix("by ")).unwrap_or(by),
    }
}

fn mark(score: &str) -> C {
    match score.replace(',', ".").parse::<f32>().unwrap_or(0.0) {
        n if n >= 8.5 => LIME,
        n if n >= 6.5 => YELLOW,
        n if n >= 5.0 => ORANGE,
        _ => PINK,
    }
}

const CREDIT: &str = "Foto: Wikimedia";

/// Proiectele de fani au pagina lor, dar nu intră în reclame.
fn fan(g: &Game) -> bool {
    let k = g.kind.to_lowercase();
    k.contains("fani") || k.contains("fan ")
}

impl Bbs<'_> {
    fn data(&self) -> Arc<Data> {
        self.site.feed.data(self.t.ro)
    }

    /// Așază poza în pagină. Cât timp este pe drum sau dacă lipsește, în locul ei stau invadatorii.
    /// Întoarce `true` dacă pagina trebuie desenată din nou când sosește.
    fn frame(&self, p: &mut Page, (x, y, w, h): (usize, usize, usize, usize), img: &Option<String>) -> bool {
        let got = img.as_ref().map_or(Ok(None), |i| self.site.feed.peek(i));
        if let Ok(Some(f)) = &got {
            p.photo(x, y, w, h, f);
            return false;
        }
        let d = if self.t.wide { w } else { w * 2 };
        let mut q = art::Pix::new(d, h * 2);
        let (nx, ny) = ((d / 15).max(1) as i32, (h / 6).max(1) as i32);
        for j in 0..ny {
            for i in 0..nx {
                let c = [CYAN, YELLOW, ORANGE, LIME][((i + j) % 4) as usize];
                q.invader((d as i32 - nx * 15) / 2 + 2 + i * 15, (h as i32 * 2 - ny * 11) / 2 + 1 + j * 11, c, (i + j) % 2 == 0);
            }
        }
        p.pix(x, y, &if p.rich { q.sky([10, 12, 48], [60, 20, 90]) } else { q });
        got.is_err()
    }

    /// Așteaptă o tastă, dar se întoarce din când în când cât timp o poză este pe drum.
    async fn key_or(&mut self, waiting: bool) -> G<Option<Key>> {
        if waiting { self.t.key_in(Duration::from_millis(400)).await } else { self.t.key().await.map(Some) }
    }

    /// Pagina din browser deschide adresa într-o filă nouă; un terminal o are scrisă pe ecran.
    async fn open(&mut self, link: &str) -> G<()> {
        let u = self.site.feed.url(link);
        if self.web && !u.contains(|c: char| c.is_control() || c.is_whitespace()) {
            self.t.raw(format!("\x1b]777;{u}\x07").into_bytes()).await?;
        }
        Ok(())
    }

    fn open_hint(&self) -> &'static str {
        match (self.web, self.t.wide) {
            (true, true) => self.t.t("O pe site  ", "O on the site  "),
            (true, false) => "O site  ",
            _ => "",
        }
    }

    fn seen(&self, img: &Option<String>) -> Option<Arc<crate::photo::Photo>> {
        img.as_ref().and_then(|i| self.site.feed.peek(i).ok().flatten())
    }

    fn look_hint(&self, img: &Option<String>) -> &'static str {
        match (self.seen(img).is_some(), self.t.wide) {
            (false, _) => "",
            (_, true) => self.t.t("P poza mare  ", "P full picture  "),
            _ => self.t.t("P poză  ", "P photo  "),
        }
    }

    /// Poza pe tot ecranul, până la prima tastă.
    async fn look(&mut self, img: &Option<String>) -> G<()> {
        let Some(f) = self.seen(img) else { return Ok(()) };
        let mut p = self.t.page();
        p.photo(0, 0, p.w, 23, &f);
        let from = img.as_deref().filter(|i| crate::feed::commons(i)).map_or("", |_| CREDIT);
        self.foot(&mut p, &format!("{}  {from}", self.t.t("Orice tastă înapoi", "Any key: back")));
        self.t.show(&p).await?;
        self.t.key().await.map(|_| ())
    }

    // ---------- Listele ----------

    pub(super) async fn stories(&mut self, kind: Shelf) -> G<()> {
        let (ro, en, tone) = match kind {
            Shelf::News => ("ȘTIRI", "NEWS", 2),
            Shelf::World => ("DIN LUME", "WORLD", 1),
            Shelf::Reviews => ("RECENZII", "REVIEWS", 0),
        };
        let (title, d) = (self.t.t(ro, en), self.data());
        match kind {
            Shelf::News => self.place("Știri RetroLab", "RetroLab news"),
            Shelf::World => self.place("Știri din lume", "World news"),
            Shelf::Reviews => self.place("Recenzii", "Reviews"),
        }
        let all = match kind { Shelf::News => &d.news, Shelf::World => &d.world, Shelf::Reviews => &d.reviews };
        // Recenziile se pot alege după fondator, iar știrile din lume după sursă.
        let of = |s: &Story| match kind { Shelf::World => s.tag.split(" · ").next().unwrap_or_default().to_string(), _ => nick(&s.by).to_string() };
        let mut groups: Vec<String> = vec![];
        if kind != Shelf::News {
            all.iter().map(of).for_each(|g| if !groups.contains(&g) { groups.push(g) });
        }
        let (mut group, mut at) = (0, 0);
        loop {
            let v: Vec<&Story> = all.iter().filter(|s| group == 0 || of(s) == groups[group - 1]).collect();
            if v.is_empty() {
                return self.tell(SKY, self.t.t("Încă nu am primit nimic de pe retrolab.ro. Încearcă peste câteva minute.", "Nothing has arrived from retrolab.ro yet. Try again in a few minutes.")).await;
            }
            at = at.min(v.len() - 1);
            let first = at / ROWS * ROWS;
            let mut p = self.head(title, tone);
            let w = p.w;
            p.right(1, SILVER, &format!("{}/{}", first / ROWS + 1, v.len().div_ceil(ROWS)));
            if group > 0 {
                p.right(2, YELLOW, &groups[group - 1]);
            }
            for (i, s) in v[first..].iter().take(ROWS).enumerate() {
                let (y, on) = (5 + i, first + i == at);
                let (k, l, n, bg) = if on { (BLACK, BLACK, BLACK, YELLOW) } else { (YELLOW, WHITE, GREY, BLACK) };
                p.fill(0, y, w, 1, ' ', WHITE, bg);
                p.put(1, y, (b'1' + i as u8) as char, k, bg);
                let mut x = 3;
                if kind == Shelf::Reviews {
                    match &s.score {
                        Some(m) => p.on(x, y, BLACK, if on { WHITE } else { mark(m) }, &format!("{m:^4}")),
                        None => p.on(x, y, n, bg, " -- "),
                    };
                    x += 5;
                }
                let when = s.by.rsplit(" · ").next().unwrap_or_default();
                let note = match (self.t.wide, kind) {
                    (false, _) => String::new(),
                    (_, Shelf::News) => when.to_string(),
                    (_, Shelf::World) => format!("{} · {when}", of(s)),
                    (_, Shelf::Reviews) => format!("{} · {when}", of(s)),
                };
                let nl = note.chars().count();
                p.on(x, y, l, bg, &cut(&s.title, w - x - 2 - nl));
                p.on(w - 1 - nl, y, n, bg, &note);
            }
            p.fill(0, 14, w, 1, '─', DARK, BLACK);
            let s = v[at];
            // Fără poză, textul primește tot locul.
            let (fw, tx) = if s.img.is_none() { (0, usize::from(self.t.wide)) } else if self.t.wide { (24, 26) } else { (15, 16) };
            let waiting = fw > 0 && self.frame(&mut p, (0, 15, fw, 8), &s.img);
            let mut y = 15;
            for l in wrap(&s.title, w - tx - 1).iter().take(if self.t.wide { 2 } else { 4 }) {
                p.text(tx, y, YELLOW, l);
                y += 1;
            }
            p.text(tx, y, CYAN, &cut(&if kind == Shelf::News { s.by.clone() } else { format!("{} · {}", s.tag, s.by) }, w - tx - 1));
            for (i, l) in wrap(&s.lead, w - tx - 1).iter().take(22 - y).enumerate() {
                p.text(tx, y + 1 + i, SILVER, l);
            }
            let by = if groups.is_empty() { "" } else if kind == Shelf::World { self.t.t("F sursa  ", "F source  ") } else if self.t.wide { self.t.t("F fondatorul  ", "F founder  ") } else { self.t.t("F autor  ", "F author  ") };
            let enter = if self.t.wide { self.t.t("ENTER citește  ", "ENTER read  ") } else { "ENTER  " };
            let hint = format!("{enter}{by}{}{}0", self.t.t("←→ pagini  ", "←→ pages  "), self.look_hint(&s.img));
            self.foot(&mut p, &hint);
            self.t.show(&p).await?;
            let Some(k) = self.key_or(waiting).await? else { continue };
            let mut go = None;
            match k {
                Key::Up => at = at.checked_sub(1).unwrap_or(v.len() - 1),
                Key::Down => at = (at + 1) % v.len(),
                Key::Left => at = at.saturating_sub(ROWS),
                Key::Right => at = (at + ROWS).min(v.len() - 1),
                Key::Enter => go = Some(at),
                Key::Char(c @ '1'..='9') => go = Some(first + c as usize - 49),
                Key::Click(_, y) if (5..14).contains(&y) => go = Some(first + y - 5),
                Key::Click(_, y) if y > 14 => go = Some(at),
                Key::Char('p' | 'P') => self.look(&s.img).await?,
                Key::Char('f' | 'F') if !groups.is_empty() => (group, at) = ((group + 1) % (groups.len() + 1), 0),
                Key::Esc | Key::Char('0') => return Ok(()),
                _ => {}
            }
            while let Some(i) = go.take().filter(|i| *i < v.len()) {
                at = i;
                go = match self.story(title, tone, kind, v[i]).await? {
                    '>' => Some((i + 1) % v.len()),
                    '<' => Some((i + v.len() - 1) % v.len()),
                    _ => None,
                };
            }
        }
    }

    /// Prima pagină a unui articol: poza, titlul, autorul și rezumatul.
    async fn cover(&mut self, head: &str, tone: usize, s: &Story, more: bool) -> G<char> {
        loop {
            let mut p = self.head(head, tone);
            let w = p.w;
            // Pe C64 caracterele sunt pătrate: poza stă în stânga, cu titlul lângă ea.
            let room = if self.t.wide { (0, 5, 44, 12) } else if self.t.pet() { (0, 5, 22, 12) } else { (0, 5, w, 8) };
            let wait = s.img.is_some() && self.frame(&mut p, room, &s.img);
            if s.img.is_none() {
                let mut y = 6;
                for l in wrap(&s.title, w - 2).iter().take(3) {
                    p.text(1, y, YELLOW, l);
                    y += 1;
                }
                if let Some(m) = &s.score {
                    p.on(1, y + 1, BLACK, mark(m), &format!(" {m}/10 "));
                    y += 2;
                }
                p.text(1, y, CYAN, &cut(&format!("{} · {}", s.tag, s.by), w - 2));
                for (i, l) in wrap(&s.lead, w - 2).iter().take(21 - y).enumerate() {
                    p.text(1, y + 2 + i, WHITE, l);
                }
            } else if self.t.wide {
                let mut y = 5;
                for l in wrap(&s.title, 33).iter().take(5) {
                    p.text(46, y, YELLOW, l);
                    y += 1;
                }
                y += 1;
                for (c, t) in [(CYAN, &s.tag), (SILVER, &s.by)] {
                    for l in wrap(t, 33).iter().take(2).filter(|l| !l.is_empty()) {
                        p.text(46, y, c, l);
                        y += 1;
                    }
                }
                if let Some(m) = &s.score {
                    let mut q = art::Pix::new(33, 8);
                    let c = mark(m);
                    let e = q.words(0, 0, &m.replace(',', "."), 7, true, |_, _| c);
                    p.pix(46, 13, &q);
                    p.text(46 + e as usize + 1, 15, GREY, "/ 10");
                }
                if s.img.as_deref().is_some_and(crate::feed::commons) {
                    p.text(46, 17, DARK, CREDIT);
                }
                for (i, l) in wrap(&s.lead, w - 2).iter().take(5).enumerate() {
                    p.text(1, 18 + i, WHITE, l);
                }
            } else if self.t.pet() {
                let mut y = 5;
                for l in wrap(&s.title, 16).iter().take(8) {
                    p.text(23, y, YELLOW, l);
                    y += 1;
                }
                if let Some(m) = &s.score {
                    p.on(23, y + 1, BLACK, mark(m), &format!(" {m}/10 "));
                    y += 2;
                }
                for l in wrap(&s.by, 16).iter().take(17usize.saturating_sub(y + 1)) {
                    p.text(23, y + 1, CYAN, l);
                    y += 1;
                }
                for (i, l) in wrap(&s.lead, w - 1).iter().take(5).enumerate() {
                    p.text(0, 18 + i, WHITE, l);
                }
            } else {
                let mut y = 13;
                for l in wrap(&s.title, w - 1).iter().take(3) {
                    p.text(0, y, YELLOW, l);
                    y += 1;
                }
                let t = match &s.score { Some(m) => format!("{m}/10 · {}", s.by), None => s.by.clone() };
                p.text(0, y, CYAN, &cut(&t, w));
                for (i, l) in wrap(&s.lead, w).iter().take(22 - y).enumerate() {
                    p.text(0, y + 1 + i, WHITE, l);
                }
            }
            let (full, turn) = if self.t.wide { (self.t.t("ENTER citește tot  ", "ENTER read on  "), self.t.t("←→ altul  ", "←→ another  ")) } else { (self.t.t("ENTER citește  ", "ENTER read  "), "←→  ") };
            self.foot(&mut p, &format!("{}{turn}{}{}0", if more { full } else { "" }, self.open_hint(), self.look_hint(&s.img)));
            self.t.show(&p).await?;
            match self.key_or(wait).await? {
                Some(Key::Char('p' | 'P')) => self.look(&s.img).await?,
                Some(Key::Click(x, y)) if x < room.2 && (room.1..room.1 + room.3).contains(&y) && self.seen(&s.img).is_some() => self.look(&s.img).await?,
                Some(Key::Enter | Key::Char(' ') | Key::Down | Key::Click(..)) if more => return Ok('\r'),
                Some(Key::Right | Key::Down) => return Ok('>'),
                Some(Key::Left | Key::Up) => return Ok('<'),
                Some(Key::Esc | Key::Enter | Key::Char('0')) => return Ok('0'),
                Some(Key::Char('o' | 'O')) => self.open(&s.link).await?,
                _ => {}
            }
        }
    }

    async fn story(&mut self, head: &str, tone: usize, kind: Shelf, s: &Story) -> G<char> {
        if kind == Shelf::World {
            // Știrile din lume se citesc la sursă: aici rămân titlul, rezumatul și adresa.
            let top = [(YELLOW, s.title.clone()), (CYAN, format!("{} · {}", s.tag, s.by))];
            let body = format!("{}\n\n{}\n{}", s.lead, self.t.t("Articolul întreg:", "The whole article:"), s.link);
            loop {
                let keys = format!("{}{}{}0", self.t.t("←→ alta  ", "←→ another  "), self.open_hint(), self.look_hint(&s.img));
                match self.read(head, tone, &top, &body, &keys, "<>op").await? {
                    'o' => self.open(&s.link).await?,
                    'p' => self.look(&s.img).await?,
                    c => return Ok(c),
                }
            }
        }
        // Textul se cere cât timp cititorul se uită la copertă.
        let (feed, link, ro) = (self.site.feed.clone(), s.link.clone(), self.t.ro);
        let text = tokio::spawn(async move { feed.article(&link, ro).await });
        let c = self.cover(head, tone, s, true).await?;
        if c != '\r' {
            return Ok(c);
        }
        if !text.is_finished() {
            let mut p = self.head(head, tone);
            p.mid(11, CYAN, self.t.t("Sun la retrolab.ro…", "Calling retrolab.ro…"));
            self.t.show(&p).await?;
        }
        let Ok(Some(a)) = text.await else {
            self.tell(RED, &format!("{}\n\n{}", self.t.t("Pagina nu a răspuns. O găsești și aici:", "The page did not answer. You can also find it here:"), self.site.feed.url(&s.link))).await?;
            return Ok('0');
        };
        if !a.notes.is_empty() || !a.plus.is_empty() {
            let c = self.sheet(head, tone, s, &a).await?;
            if c != '\r' {
                return Ok(c);
            }
        }
        let keys = format!("{}{}0", self.t.t("←→ altul  ", "←→ another  "), self.open_hint());
        let top = [(YELLOW, s.title.clone()), (GREY, s.by.clone())];
        loop {
            match self.read(head, tone, &top, &a.text, &keys, "<>o").await? {
                'o' => self.open(&s.link).await?,
                c => return Ok(c),
            }
        }
    }

    /// Fișa unei recenzii: notele pe categorii, ce a plăcut și ce nu.
    async fn sheet(&mut self, head: &str, tone: usize, s: &Story, a: &crate::feed::Article) -> G<char> {
        let mut p = self.head(head, tone);
        let (w, wide) = (p.w, self.t.wide);
        p.text(1, 5, YELLOW, &cut(&s.title, w - 2));
        let mut y = 7;
        let (bar, at) = if wide { (30, 26) } else { (12, 20) };
        let all = s.score.iter().map(|m| (self.t.t("NOTA", "SCORE").to_string(), m.clone()));
        for (n, m) in all.chain(a.notes.iter().cloned()).take(if wide { 7 } else { 6 }) {
            let v = (m.replace(',', ".").parse::<f32>().unwrap_or(0.0) * 10.0) as u64;
            p.text(1, y, SILVER, &cut(&n, at - 2));
            p.fill(at, y, bar, 1, '▄', DARK, BLACK);
            p.fill(at, y, bar * v as usize / 100, 1, '▄', mark(&m), BLACK);
            p.text(at + bar + 1, y, WHITE, &m);
            y += 1;
        }
        y += 1;
        let add = |p: &mut Page, x: usize, mut y: usize, w: usize, c: C, t: &str, sign: &str, l: &[String]| {
            p.text(x, y, c, t);
            y += 1;
            for i in l {
                for (k, r) in wrap(i, w - 2).iter().enumerate() {
                    if y < 23 {
                        p.text(x, y, c, if k == 0 { sign } else { " " });
                        p.text(x + 2, y, WHITE, r);
                        y += 1;
                    }
                }
            }
            y
        };
        let (good, bad) = (self.t.t("Ne-a plăcut", "We liked"), self.t.t("Nu ne-a plăcut", "We did not like"));
        if wide {
            add(&mut p, 1, y, 37, LIME, good, "+", &a.plus);
            add(&mut p, 41, y, 37, PINK, bad, "-", &a.minus);
        } else {
            let y = add(&mut p, 1, y, w - 1, LIME, good, "+", &a.plus);
            add(&mut p, 1, y, w - 1, PINK, bad, "-", &a.minus);
        }
        self.foot(&mut p, self.t.t("ENTER recenzia  ←→ alta  0", "ENTER the review  ←→ another  0"));
        self.t.show(&p).await?;
        loop {
            match self.t.key().await? {
                Key::Enter | Key::Char(' ') | Key::Down | Key::Click(..) => return Ok('\r'),
                Key::Right => return Ok('>'),
                Key::Left => return Ok('<'),
                Key::Esc | Key::Char('0') => return Ok('0'),
                _ => {}
            }
        }
    }

    // ---------- Revista ----------

    pub(super) async fn magazine(&mut self) -> G<()> {
        self.place("Revista RetroLab", "RetroLab magazine");
        let d = self.data();
        let m = &d.magazine;
        if m.chapters.is_empty() {
            return self.tell(SKY, self.t.t("Revista nu a ajuns încă aici. O găsești pe retrolab.ro.", "The magazine has not arrived yet. Find it on retrolab.ro.")).await;
        }
        let (title, mut sel, mut pages) = (self.t.t("REVISTA", "MAGAZINE"), 0, 0);
        loop {
            let mut p = self.head(title, 4);
            let (w, wide) = (p.w, self.t.wide);
            if wide {
                p.right(1, YELLOW, &m.number);
            } else {
                p.mid(5, SILVER, &m.number);
            }
            let (x, y, room) = if wide { (28, 9, 12) } else { (0, 6, 12) };
            let waiting = wide && self.frame(&mut p, (0, 5, 26, 18), &m.cover);
            if wide {
                // La fiecare câteva secunde, altă noutate din număr.
                let n = m.points.len().max(1);
                for (i, l) in wrap(m.points.get(pages % n).map_or("", String::as_str), w - x - 1).iter().take(3).enumerate() {
                    p.text(x, 5 + i, SILVER, l);
                }
            }
            let items: Vec<Item> = m.chapters.iter().take(room).enumerate().map(|(i, c)| Item { key: (b'a' + i as u8) as char, label: format!("{:>2}  {}", c.page, c.title), x, y: y + i, w: w - x }).collect();
            if let (true, Some(u)) = (wide, &m.pdf) {
                p.text(x, 22, DARK, &cut(&format!("PDF: {}", self.site.feed.url(u).trim_start_matches("https://")), w - x));
            }
            self.foot(&mut p, self.t.t("săgeți + ENTER sau litera  0 înapoi", "arrows + ENTER or the letter  0 back"));
            let tick = if waiting { Some(Duration::from_millis(400)) } else if wide { Some(Duration::from_secs(6)) } else { None };
            match self.pick(&p, &items, &mut sel, tick).await? {
                Pick::Item(mut i) => loop {
                    let c = &m.chapters[i];
                    let first = c.text.split("\n\n").next().unwrap_or_default();
                    let s = Story { link: format!("/revista.php#p{}", c.page), title: c.title.clone(), lead: first.into(), tag: c.tag.clone(), by: c.by.clone(), score: None, img: c.img.clone() };
                    let n = m.chapters.len();
                    let mut k = self.cover(title, 4, &s, true).await?;
                    if k == '\r' {
                        let by = [&c.tag, &c.by].into_iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
                        k = self.read(title, 4, &[(YELLOW, c.title.clone()), (GREY, by)], &c.text, self.t.t("←→ alt articol  0", "←→ another article  0"), "<>").await?;
                    }
                    i = match k { '>' => (i + 1) % n, '<' => (i + n - 1) % n, _ => break };
                    sel = i.min(room - 1);
                },
                Pick::Back => return Ok(()),
                Pick::Tick if !waiting => pages += 1,
                _ => {}
            }
        }
    }

    // ---------- Jocurile programART ----------

    /// Jocurile de pe site sau, până sosesc, câteva știute dinainte.
    fn ads(&self) -> Vec<Game> {
        let d = self.data();
        if !d.games.is_empty() {
            return d.games.clone();
        }
        let g = |name: &str, kind: &str, text: &str, link: &str, color| Game { name: name.into(), kind: kind.into(), text: text.into(), link: link.into(), color, ..Game::default() };
        let t = &self.t;
        vec![
            g("Caseta lui Bitu", t.t("Arcade pe 8 biți", "8-bit arcade"), t.t("Un robot mic cu șenile adună casetele cu muzică împrăștiate de Z80-Overlord. În browser, pe Windows, pe ZX Spectrum și pe Commodore 64.", "A small robot on tracks collects the music tapes scattered by the Z80-Overlord. In the browser, on Windows, on the ZX Spectrum and on the Commodore 64."), "https://bitu.programart.ro/", [245, 197, 24]),
            g("Varro și Ora Furată", t.t("Aventură point and click", "Point and click adventure"), t.t("Un oraș și-a pierdut ora dintre opt și nouă, iar odată cu ea a dispărut o fată. Pentru Windows 11 și, adevărat, pentru MS-DOS.", "A town has lost the hour between eight and nine, and a girl vanished with it. For Windows 11 and, truly, for MS-DOS."), "https://orafurata.programart.ro/", [242, 179, 61]),
            g("Zona Neutră", t.t("Strategie în timp real", "Real-time strategy"), t.t("Șapte facțiuni, lupte în spațiu și pe planete, o campanie cu 35 de misiuni și joc în rețea.", "Seven factions, battles in space and on planets, a campaign of 35 missions and network play."), "https://zonaneutra.ro/", [255, 107, 0]),
        ]
    }

    fn poster(&self, g: &Game) -> (Page, bool) {
        let mut p = self.t.page();
        let (w, c) = (p.w, tint(g.color.map(f32::from)));
        for x in 0..w {
            p.put(x, 0, ' ', WHITE, art::stripe(x, w, p.rich));
        }
        let label = self.t.t(" RECLAMĂ · programART ", " ADVERT · programART ");
        p.on(1, 0, BLACK, WHITE, label);
        let name: Vec<String>;
        let wait;
        if self.t.wide {
            wait = self.frame(&mut p, (0, 2, 50, 14), &g.img);
            name = wrap(&g.name, 27);
            let mut y = 2;
            for l in name.iter().take(3) {
                p.text(52, y, c, l);
                y += 1;
            }
            for l in wrap(&g.kind, 27).iter().take(2) {
                p.text(52, y, SILVER, l);
                y += 1;
            }
            let mut x = 52;
            y += 1;
            for t in &g.tags {
                let n = t.chars().count() + 2;
                if x + n > w {
                    (x, y) = (52, y + 1);
                }
                if y < 9 {
                    p.on(x, y, BLACK, c, &format!(" {t} "));
                }
                x += n + 1;
            }
            y += 2;
            for (n, t) in g.facts.iter().take(16usize.saturating_sub(y)) {
                let e = p.text(52, y, WHITE, n);
                p.text(e + 1, y, SILVER, &cut(t, w - e - 1));
                y += 1;
            }
            for (i, l) in wrap(&g.text, w - 2).iter().take(if g.note.is_empty() { 5 } else { 4 }).enumerate() {
                p.text(1, 17 + i, WHITE, l);
            }
            p.text(1, 21, GREY, &cut(&g.note, w - 2));
        } else {
            let h = if self.t.pet() { 13 } else { 9 };
            wait = self.frame(&mut p, (0, 1, w, h), &g.img);
            p.text(1, h + 2, c, &cut(&g.name, w - 2));
            p.text(1, h + 3, SILVER, &cut(&g.kind, w - 2));
            for (i, l) in wrap(&g.text, w - 2).iter().take(17 - h).enumerate() {
                p.text(1, h + 4 + i + usize::from(h == 9), WHITE, l);
            }
        }
        p.text(1, 22, CYAN, &cut(&format!("► {}", self.site.feed.url(&g.link).trim_start_matches("https://").trim_end_matches('/')), w - 2));
        (p, wait)
    }

    pub(super) async fn games_shop(&mut self, from: Option<usize>) -> G<()> {
        self.place("Jocuri programART", "programART games");
        let v = self.ads();
        let mut i = from.unwrap_or(0).min(v.len() - 1);
        loop {
            let (mut p, waiting) = self.poster(&v[i]);
            let n = format!(" {}/{} ", i + 1, v.len());
            let x = p.w - n.len() - 1;
            p.on(x, 0, BLACK, WHITE, &n);
            let turn = if self.t.wide { self.t.t("←→ alt joc  ", "←→ another game  ") } else { self.t.t("←→ alt joc  ", "←→ game  ") };
            self.foot(&mut p, &format!("{turn}{}{}0", self.open_hint(), self.look_hint(&v[i].img)));
            self.t.show(&p).await?;
            match self.key_or(waiting).await? {
                Some(Key::Char('p' | 'P')) => self.look(&v[i].img).await?,
                Some(Key::Right | Key::Down | Key::Enter | Key::Char(' ') | Key::Click(..)) => i = (i + 1) % v.len(),
                Some(Key::Left | Key::Up) => i = (i + v.len() - 1) % v.len(),
                Some(Key::Char('o' | 'O')) => self.open(&v[i].link).await?,
                Some(Key::Esc | Key::Char('0')) => return Ok(()),
                _ => {}
            }
        }
    }

    /// O reclamă pe tot ecranul, până la prima tastă. Fiecare vizită începe cu alt joc.
    pub(super) async fn advert(&mut self) -> G<()> {
        let v: Vec<Game> = self.ads().into_iter().filter(|g| !fan(g)).collect();
        let Some(g) = v.get(self.seat as usize % v.len().max(1)) else { return Ok(()) };
        loop {
            let (mut p, waiting) = self.poster(g);
            self.foot(&mut p, &format!("{}{}", self.t.t("Orice tastă continuă  ", "Any key goes on  "), self.open_hint()));
            self.t.show(&p).await?;
            match self.key_or(waiting).await? {
                Some(Key::Char('o' | 'O')) => self.open(&g.link).await?,
                Some(_) => return Ok(()),
                None => {}
            }
        }
    }

    // ---------- Banda din meniu ----------

    pub(super) fn slides(&self) -> Vec<Slide> {
        let d = self.data();
        let t = |ro, en| self.t.t(ro, en);
        let story = |k, i: usize| {
            let (v, tag, color) = match k { Shelf::News => (&d.news, t("ȘTIRI RETROLAB", "RETROLAB NEWS"), CYAN), Shelf::World => (&d.world, t("DIN LUME", "WORLD"), LIME), Shelf::Reviews => (&d.reviews, t("RECENZIE", "REVIEW"), YELLOW) };
            v.get(i).map(|s| {
                let title = match &s.score { Some(m) => format!("{m} · {}", s.title), None => s.title.clone() };
                Slide { tag, color, title, text: s.lead.clone(), img: s.img.clone(), to: To::Story(k, i) }
            })
        };
        let mut ads = self.ads().into_iter().enumerate().filter(|g| !fan(&g.1)).map(|(i, g)| Slide { tag: t("RECLAMĂ", "ADVERT"), color: ORANGE, title: g.name, text: g.text, img: g.img, to: To::Game(i) }).collect::<Vec<_>>().into_iter();
        let magazine = d.magazine.chapters.first().map(|_| Slide { tag: t("REVISTA", "MAGAZINE"), color: PINK, title: format!("{} · {}", t("Revista RetroLab", "RetroLab magazine"), d.magazine.number), text: d.magazine.points.join(" · "), img: d.magazine.chapters.iter().find_map(|c| c.img.clone()), to: To::Magazine });
        let wall = self.site.store.wall(1).ok().and_then(|mut v| v.pop()).map(|(_, who, text, _)| Slide { tag: t("PE ZID", "THE WALL"), color: SKY, title: who, text, img: None, to: To::Wall });
        let mut v = vec![story(Shelf::News, 0), ads.next(), story(Shelf::Reviews, 0), magazine, ads.next(), story(Shelf::News, 1), wall, ads.next(), story(Shelf::Reviews, 1), story(Shelf::World, 0), ads.next()];
        v.extend(ads.map(Some));
        v.into_iter().flatten().collect()
    }

    pub(super) async fn follow(&mut self, to: To) -> G<()> {
        match to {
            To::Story(k, i) => {
                let d = self.data();
                let (v, head, tone) = match k { Shelf::News => (&d.news, self.t.t("ȘTIRI", "NEWS"), 2), Shelf::World => (&d.world, self.t.t("DIN LUME", "WORLD"), 1), Shelf::Reviews => (&d.reviews, self.t.t("RECENZII", "REVIEWS"), 0) };
                let mut at = Some(i);
                while let Some(s) = at.and_then(|i| v.get(i)) {
                    at = match self.story(head, tone, k, s).await? { '>' => at.map(|i| i + 1), '<' => at.and_then(|i| i.checked_sub(1)), _ => None };
                }
                Ok(())
            }
            To::Magazine => self.magazine().await,
            To::Game(i) => self.games_shop(Some(i)).await,
            To::Wall => self.wall().await,
        }
    }

    /// Banda de jos: o știre, o recenzie, o reclamă sau un gând de pe zid, pe rând.
    pub(super) fn banner(&self, p: &mut Page, s: &Slide) {
        let w = p.w;
        if self.t.wide {
            if s.to == To::Wall {
                p.fill(0, 17, w, 6, ' ', WHITE, BLACK);
                p.on(1, 18, BLACK, s.color, &format!(" {} ", s.tag));
                p.mid(20, WHITE, &cut(&format!("„{}”", s.text), w - 2));
                p.mid(21, GREY, &s.title);
                return;
            }
            let x = if s.img.is_some() { 24 } else { 1 };
            if s.img.is_some() {
                self.frame(p, (0, 17, 22, 6), &s.img);
            }
            let e = p.on(x, 18, BLACK, s.color, &format!(" {} ", s.tag));
            p.text(e + 1, 18, DARK, self.t.t("6 sau clic deschide", "6 or click opens"));
            for (i, l) in wrap(&s.text, w - x - 2).iter().take(4).enumerate() {
                p.text(x, 19 + i, SILVER, l);
            }
        } else {
            for (i, l) in wrap(&s.text, w - 2).iter().take(2).enumerate() {
                p.text(1, 21 + i, SILVER, l);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nicknames() {
        assert_eq!(nick("de Mihai „Mişi” Gerlach · 30 dec. 2026"), "Mişi");
        assert_eq!(nick("by Mihai “Mişi” Gerlach · 30 Dec 2026"), "Mişi");
        assert_eq!(nick("de redacția RetroLab"), "redacția RetroLab");
        assert_eq!((mark("9,1"), mark("7"), mark("4,4"), mark("?")), (LIME, YELLOW, PINK, PINK));
    }
}
