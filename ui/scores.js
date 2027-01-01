// Scorul citit din memoria jocului. Un joc reluat de unde a rămas se numără mai departe;
// după „Revino la salvare”, numai de la următorul joc început de la zero.
import { scorePut } from "./api.js";
import { t, num, toast } from "./util.js";

/** Valoarea scorului, după felul în care o ține jocul; null = nu se știe încă. `over` din catalog se citește la fel și spune când s-a terminat jocul: la zero vieți, ori la valoarea `is`. */
async function read(s, peek) {
  for (const [addr, is] of s.if ?? []) if ((await peek(addr, 1))[0] !== is) return null;
  if (s.basic) return basic(s.basic, peek);
  if (s.byte) return (await peek(s.byte, 1))[0];
  const b = await peek(s.at, s.digits ?? 2);
  if (s.digits) return b.every((d) => d <= 9) ? b.reduce((n, d) => n * 10 + d, 0) : null;
  return (b[0] + 256 * b[1]) * (s.mul ?? 1);
}

/** O variabilă cu nume de o literă din BASIC-ul Spectrum, dacă este un număr întreg mic. */
async function basic(name, peek) {
  const word = async (a) => { const b = await peek(a, 2); return b[0] + 256 * b[1]; };
  let at = await word(23627);
  const end = await word(23641), want = name.charCodeAt(0) & 31;
  if (at < 23755 || end <= at || end - at > 8192) return null;
  const m = await peek(at, end - at);
  for (let i = 0; i < m.length && m[i] !== 0x80;) {
    const kind = m[i] >> 5, len = m[i + 1] + 256 * m[i + 2];
    if (kind === 3) { if ((m[i] & 31) === want) return m[i + 1] === 0 && m[i + 2] === 0 ? m[i + 3] + 256 * m[i + 4] : null; i += 6; }
    else if (kind === 7) i += 19;
    else if (kind === 5) { i++; while (m[i] < 128) i++; i += 6; }
    else i += 3 + len;
  }
  return null;
}

export function follow(run, api, was) {
  let armed = !!was, best = Math.min(+was?.best || 0, run.score.max), sent = 0, busy = false, last = null;
  run.tally = () => (armed ? { best } : null);
  run.reset = () => { armed = false; last = null; best = 0; };
  const send = async (end) => {
    // Un scor făcut în doi nu este al nimănui.
    if (best <= sent || run.duo) return;
    const score = (sent = best);
    const r = await scorePut(run.id, score).catch(() => null);
    if (end && r?.place) toast(t("sc_place", { s: num(score), n: num(r.place) }));
    else if (end && r?.guest) toast(t("sc_guest", { s: num(score) }));
  };
  const look = async () => {
    if (busy) return;
    busy = true;
    try {
      const v = await read(run.score, api.peek);
      // Sfârșitul jocului: au rămas zero vieți, ori jocul a trecut singur la demonstrație.
      const over = v == null || (run.score.over && (await read(run.score.over, api.peek)) === (run.score.over.is ?? 0));
      if (armed && best > 0 && over) { await send(true); best = 0; armed = false; last = null; return; }
      if (v == null || v > run.score.max || over) return;
      // Jocul care se termină revine la zero: atunci se trimite scorul dinainte.
      if (v === 0) { if (armed && last > 0) { await send(true); best = 0; } armed = true; }
      if (armed && v > best) best = v;
      last = v;
    } finally { busy = false; }
  };
  const timer = setInterval(() => look().catch(() => {}), 1000);
  return { stop: async () => { clearInterval(timer); await look().catch(() => {}); await send(true); } };
}
