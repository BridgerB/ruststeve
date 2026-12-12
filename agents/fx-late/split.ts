// node split.ts <dir> <lanes>: split each lane's hunt ticks (first "burrow built" to the end) by what the bot was doing.
// States: none (no calm ticking enderman), noline/beyond/skipped/inline (a calm ticking one near, why it is not provoked),
// calmB (a calm one too near, held in B), provoke (stare tries), angry (provoked, no blow yet), fight (first blow to kill),
// collect, build (burrow mend), move (burrow moved .. burrow built), other:<task> (escape, eat, craft, dig, ...).
// The active hunt (issue-fx-late-hunt): the hunt starts at the first "perch at" or "stalk enderman" too; stalk (the walk
// to an enderman), perch-build (the pillar), perch-wait (on the top, none in line), ground (off a perch, choosing),
// and provoke/angry/fight/collect as above. Counts: perches, perch hits, stalks.
import { readFileSync, existsSync } from 'node:fs';
const [dir, nl] = [process.argv[2], +process.argv[3]];
const tot = new Map<string, number>();
const T = { lanes: 0, hunt: 0, kills: 0, provokes: 0, angers: 0, deaths: 0, perches: 0, perchHits: 0, stalks: 0, perchLeft: 0, outOfReach: 0 };
const add = (m: Map<string, number>, k: string, v: number) => m.set(k, (m.get(k) ?? 0) + v);
for (let n = 0; n < nl; n++) {
  const p = `${dir}/lane-${n}/rs-l${String(n).padStart(2, '0')}-b00`;
  if (!existsSync(p + '.ledger.txt')) { console.log(n, 'missing'); continue; }
  const L = readFileSync(p + '.ledger.txt', 'utf8').split('\n');
  const C = readFileSync(p + '.case.txt', 'utf8');
  const end = +(C.match(/(\d+) server ticks/)?.[1] ?? C.match(/at tick (\d+)/)?.[1] ?? 0);
  const m = new Map<string, number>();
  let state = '', since = 0, moving = false, started = false, kills = 0, provokes = 0, angers = 0, next = '';
  const stack: string[] = [];
  const set = (s: string, t: number) => { if (s === state) return; if (state) add(m, state, t - since); state = s; since = t; };
  for (const l of L) {
    const x = l.match(/^\s*(\d+) (.*)$/);
    if (!x) continue;
    const t = +x[1], s = x[2];
    if (!started) {
      if (s.includes('note burrow built') || s.startsWith('note perch at') || s.startsWith('note stalk enderman')) { started = true; state = 'none'; since = t; }
      else continue;
    }
    if (s.startsWith('note perch: hurt by an enderman')) T.perchHits++;
    if (s.startsWith('note perch left: none in sight')) T.perchLeft++;
    if (/^note enderman \d+ out of the perch's reach/.test(s)) T.outOfReach++;
    if (s.startsWith('note stalk enderman')) { T.stalks++; next = 'stalk'; continue; }
    if (s.startsWith('note collect pearl') && s.includes('a walk to it')) { next = 'collect'; continue; }
    if (/^note perch at \S+ \S+ \S+ over/.test(s) || s.startsWith('note perch left')) { stack.length = 0; set('ground', t); continue; }
    if (s.startsWith('note perch at')) { T.perches++; stack.length = 0; set('perch-build', t); continue; }
    if (s.startsWith('note perch built at') || s.startsWith('note pearls row perch-wait')) { set('perch-wait', t); continue; }
    if (s.startsWith('note pearls row perch-build')) { set('perch-build', t); continue; }
    if (s.startsWith('note pearls row perch-hold')) { if (state !== 'fight') set('angry', t); continue; }
    if (s.startsWith('note stalk: no enderman known')) { set('none', t); continue; }
    if (s.startsWith('note burrow moved')) { moving = true; stack.length = 0; set('move', t); continue; }
    if (s.startsWith('note burrow built')) { moving = false; stack.length = 0; set('none', t); continue; }
    const st = s.match(/^start #\d+ ([a-z-]+)/);
    if (st) {
      if (next) { stack.length = 0; stack.push('ground'); set(next, t); next = ''; continue; }
      if (!moving) { stack.push(state.startsWith('other:') ? stack.pop() ?? 'none' : state); set('other:' + st[1], t); }
      continue;
    }
    if (/^end #\d+ /.test(s) && (state === 'stalk' || state === 'collect') && !moving) { set('ground', t); continue; }
    if (/^end #\d+ /.test(s)) { if (!moving && state.startsWith('other:')) set(stack.pop() ?? 'none', t); continue; }
    if (moving) continue;
    if (s.startsWith('note provoke enderman') && s.includes('(from ')) provokes++;
    if (s.startsWith('note provoked enderman')) { angers++; set('angry', t); continue; }
    if (/^note enderman \d+ killed/.test(s)) { kills++; set('none', t); continue; }
    if (s.startsWith('blow landed on enderman') && state === 'angry') { set('fight', t); continue; }
    if (state.startsWith('other:')) continue;
    if (s.startsWith('note pearls row wait')) { if (!/^(none|noline|beyond|skipped|inline)$/.test(state)) set('none', t); continue; }
    if (s.startsWith('note pearls row provoke')) { set('provoke', t); continue; }
    if (s.startsWith('note pearls row collect')) { set('collect', t); continue; }
    if (s.startsWith('note pearls row build')) { set('build', t); continue; }
    if (s.startsWith('note pearls row hold')) { if (/angry/.test(s)) { if (state !== 'fight') set('angry', t); } else set('calmB', t); continue; }
    if (s.startsWith('note waiting at the burrow') && /^(none|noline|beyond|skipped|inline|calmB|provoke)$/.test(state)) {
      const w = s.includes('no calm ticking') ? 'none' : s.includes('no line from') ? 'noline' : s.includes('beyond provoke') ? 'beyond'
        : s.includes('skipped after') ? 'skipped' : s.includes('in line') ? 'inline' : 'none';
      if (state !== 'provoke' && state !== 'calmB') set(w, t);
    }
  }
  if (state) add(m, state, end - since);
  const hunt = [...m.values()].reduce((a, b) => a + b, 0);
  const ending = (C.split('\n')[3] ?? '').replace('ending: ', '').slice(0, 44);
  console.log(n, ending, 'hunt', hunt, 'kills', kills, 'provokes', provokes, 'angers', angers,
    [...m].sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${v}`).join(', '));
  for (const [k, v] of m) add(tot, k.startsWith('other:') ? k : k, v);
  T.lanes++; T.hunt += hunt; T.kills += kills; T.provokes += provokes; T.angers += angers; if (/Death/.test(ending)) T.deaths++;
}
console.log(T, 'kills/10k', (T.kills / T.hunt * 1e4).toFixed(3));
for (const [k, v] of [...tot].sort((a, b) => b[1] - a[1])) console.log(k.padEnd(18), String(v).padStart(8), (v / T.hunt * 100).toFixed(1) + '%');
