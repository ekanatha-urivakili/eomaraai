// Makes the architecture diagrams in docs/architecture from the plain text in docs/architecture/source.
//
//   node scripts/architecture.mjs          writes the pages
//   node scripts/architecture.mjs --check  only says whether the pages fit the text
//
// Each page is an HTML file as draw.io exports it: it opens in a browser, and in draw.io (File, Open) as a diagram to edit.
// draw.io reads such a file as XML, so the pages have to be well-formed XML too.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const HOME = join(dirname(fileURLToPath(import.meta.url)), '..', 'docs', 'architecture');
const esc = (t) => String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const LOOK = {
  person: ['#F5F5F5', '#666666'], app: ['#DAE8FC', '#6C8EBF'], engine: ['#E1D5E7', '#9673A6'],
  store: ['#D5E8D4', '#82B366'], outside: ['#FFE6CC', '#D79B00'], guard: ['#F8CECC', '#B85450'],
};
/** Who takes part in the sequence diagrams: name, kind, and where it is in the code. */
const WHO = Object.fromEntries(readFileSync(join(HOME, 'source', 'parts.txt'), 'utf8').split('\n').filter((l) => l.trim() && !l.startsWith('#'))
  .map((l) => { const [id, name, kind, where = ''] = l.split('|').map((x) => x.trim()); if (!LOOK[kind]) throw new Error(`parts.txt: ${l}`); return [id, { name, kind, where }]; }));

// ---- cells of draw.io ----

class Page {
  cells = []; n = 1;
  add(value, style, x, y, w, h) {
    this.cells.push(`<mxCell id="c${++this.n}" value="${esc(value)}" style="${esc(style)}" vertex="1" parent="1"><mxGeometry x="${x}" y="${y}" width="${w}" height="${h}" as="geometry"/></mxCell>`);
    return `c${this.n}`;
  }
  /** A line between points. from and to are cells it stays connected to, if it has any. */
  line(value, style, points, from, to) {
    const [a, z] = [points[0], points.at(-1)];
    const between = points.slice(1, -1).map(([x, y]) => `<mxPoint x="${x}" y="${y}"/>`).join('');
    this.cells.push(`<mxCell id="c${++this.n}" value="${esc(value)}" style="${esc(style)}" edge="1" parent="1"${from ? ` source="${from}"` : ''}${to ? ` target="${to}"` : ''}><mxGeometry relative="1" as="geometry"><mxPoint x="${a[0]}" y="${a[1]}" as="sourcePoint"/><mxPoint x="${z[0]}" y="${z[1]}" as="targetPoint"/>${between ? `<Array as="points">${between}</Array>` : ''}</mxGeometry></mxCell>`);
  }
  text(value, x, y, w, h, style = '') { return this.add(value, `text;html=1;whiteSpace=wrap;align=left;verticalAlign=top;fontColor=#222222;${style}`, x, y, w, h); }
  xml(id, name, w, h) {
    return `<diagram id="${esc(id)}" name="${esc(name)}"><mxGraphModel dx="1000" dy="800" grid="0" gridSize="10" guides="1" tooltips="1" connect="1" arrows="1" fold="1" page="1" pageScale="1" pageWidth="${w}" pageHeight="${h}" background="#FFFFFF" math="0" shadow="0"><root><mxCell id="0"/><mxCell id="1" parent="0"/>${this.cells.join('')}</root></mxGraphModel></diagram>`;
  }
}
/** Breaks a text into lines that fit. draw.io measures the letters itself, so this leaves some room. */
function lines(text, width, letter = 6.2) {
  const most = Math.max(8, Math.floor(width / letter));
  const out = [''];
  for (const word of text.split(/\s+/)) {
    if (out.at(-1) && out.at(-1).length + word.length + 1 > most) out.push(word);
    else out[out.length - 1] += (out.at(-1) ? ' ' : '') + word;
  }
  // Code that goes on in the next row ends in this one and begins there again.
  for (let i = 0; i < out.length - 1; i++) if (out[i].split('`').length % 2 === 0) { out[i] += '`'; out[i + 1] = '`' + out[i + 1]; }
  return out;
}
const bold = (t) => esc(t).replace(/`([^`]+)`/g, '<font face="Courier New">$1</font>');

// ---- sequence diagrams ----

/**
 * == id | title | apps          a new diagram
 * what: one sentence            code: files
 * with: person, web, db         who takes part, from left to right
 * a > b: text                   a call     b >> a: text   an answer
 * alt / opt / loop / else / end frames     note: text     something to know
 */
function read(name) {
  const all = [];
  let d;
  readFileSync(join(HOME, 'source', name), 'utf8').split('\n').forEach((raw, i) => {
    const l = raw.trim();
    const wrong = (why) => { throw new Error(`${name}:${i + 1}: ${why}: ${l}`); };
    if (!l || l.startsWith('#')) return;
    let m;
    if ((m = /^== (\S+) \| ([^|]+) \| (.+)$/.exec(l))) { all.push(d = { id: m[1], title: m[2].trim(), apps: m[3].split(',').map((x) => x.trim()), steps: [], notes: [] }); return; }
    if (!d) wrong('a diagram starts with ==');
    if ((m = /^(what|code): (.+)$/.exec(l))) d[m[1]] = m[2];
    else if ((m = /^with: (.+)$/.exec(l))) { d.who = m[1].split(',').map((x) => x.trim()); d.who.forEach((w) => WHO[w] || wrong(`nobody is called ${w}`)); }
    else if ((m = /^note: (.+)$/.exec(l))) d.notes.push(m[1]);
    else if ((m = /^(alt|opt|loop|else) (.+)$/.exec(l))) d.steps.push({ kind: m[1], text: m[2] });
    else if (l === 'end') d.steps.push({ kind: 'end' });
    else if ((m = /^(\w+) (>>?) (\w+): (.+)$/.exec(l))) {
      if (!d.who?.includes(m[1]) || !d.who.includes(m[3])) wrong('one of them is not in with:');
      d.steps.push({ kind: 'say', from: m[1], to: m[3], back: m[2] === '>>', text: m[4] });
    } else wrong('this is not understood');
  });
  for (const x of all) {
    if (!x.what || !x.code || !x.who) throw new Error(`${name}: ${x.id} needs what:, code: and with:`);
    const open = x.steps.reduce((n, s) => n + (['alt', 'opt', 'loop'].includes(s.kind) ? 1 : s.kind === 'end' ? -1 : 0), 0);
    if (open) throw new Error(`${name}: ${x.id} has a frame without an end`);
    x.count = x.steps.filter((s) => s.kind === 'say').length;
  }
  return all;
}

const GAP = 205; const BOX = 150; const LEFT = 40;
function draw(d, number) {
  const p = new Page();
  const at = Object.fromEntries(d.who.map((w, i) => [w, LEFT + 25 + BOX / 2 + i * GAP]));
  const selfLast = d.steps.some((s) => s.kind === 'say' && s.from === s.to && s.from === d.who.at(-1));
  const width = Math.max(760, LEFT * 2 + 50 + BOX + (d.who.length - 1) * GAP + (selfLast ? 120 : 0));
  p.text(`<b>${esc(number)} ${esc(d.title)}</b>`, LEFT, 16, width - 80, 28, 'fontSize=18;');
  const what = lines(d.what, width - 90, 6);
  p.text(bold(d.what), LEFT, 44, width - 80, what.length * 16 + 4, 'fontSize=12;');
  let y = 52 + what.length * 16;
  p.text(`Code: ${esc(d.code)}`, LEFT, y, width - 80, 18, 'fontSize=11;fontColor=#666666;');
  const top = y + 30;
  y = top + 62;
  // The lifelines are as long as the talk, so they are drawn first but known last.
  const lifelines = p.cells.length;
  const frames = [];
  const later = []; // the numbers stand above everything else
  let n = 0;
  for (const s of d.steps) {
    if (s.kind === 'say') {
      n++;
      const [a, b] = [at[s.from], at[s.to]];
      const self = a === b;
      const span = self ? GAP - 50 : Math.abs(b - a) - 34;
      const said = lines(s.text, span);
      const high = said.length * 14 + 6;
      const style = `html=1;rounded=0;strokeColor=#333333;${s.back ? 'dashed=1;endArrow=open;endFill=0;' : 'endArrow=block;endFill=1;'}`;
      if (self) {
        const body = Math.max(high, 26);
        p.line('', style, [[a, y + 6], [a + 30, y + 6], [a + 30, y + body], [a, y + body]]);
        p.text(said.map(bold).join('<br>'), a + 36, y + 2, span, high, 'fontSize=12;labelBackgroundColor=#FFFFFF;spacing=0;');
        later.push([n, a, y + 6]);
        y += body + 18;
      } else {
        const x = Math.min(a, b) + 17;
        p.text(said.map(bold).join('<br>'), x, y, span, high, 'fontSize=12;align=center;verticalAlign=bottom;labelBackgroundColor=#FFFFFF;spacing=0;');
        p.line('', style, [[a, y + high + 3], [b, y + high + 3]]);
        later.push([n, a, y + high + 3]);
        y += high + 20;
      }
    } else if (s.kind === 'end') {
      const f = frames.pop();
      p.cells[f.cell] = p.cells[f.cell].replace('HEIGHT', y - f.y + 2);
      y += 16;
    } else if (s.kind === 'else') {
      const f = frames.at(-1);
      y += 4;
      p.line('', 'html=1;endArrow=none;dashed=1;strokeColor=#999999;', [[f.x, y], [f.x + f.w, y]]);
      p.text(`[${bold(s.text)}]`, f.x + 8, y + 3, f.w - 16, 18, 'fontSize=11;fontStyle=2;fontColor=#555555;');
      y += 28;
    } else {
      const inset = frames.length * 9;
      const f = { x: LEFT + inset - 14, w: width - 2 * (LEFT + inset - 14), y, cell: p.cells.length };
      const tab = 46;
      p.add(`<b>${s.kind}</b>`, `shape=umlFrame;whiteSpace=wrap;html=1;pointerEvents=0;width=${tab};height=20;strokeColor=#999999;fillColor=#F5F5F5;fontSize=11;fontColor=#333333;`, f.x, y, f.w, 'HEIGHT');
      p.text(`[${bold(s.text)}]`, f.x + tab + 10, y + 2, f.w - tab - 20, 18, 'fontSize=11;fontStyle=2;fontColor=#555555;');
      frames.push(f);
      y += 32;
    }
  }
  const bottom = y + 6;
  const rest = p.cells.splice(lifelines);
  for (const w of d.who) {
    const { name, kind, where } = WHO[w];
    const [fill, stroke] = LOOK[kind];
    p.add(`<b>${esc(name)}</b>${where ? `<br><font style="font-size:10px">${esc(where)}</font>` : ''}`,
      `shape=umlLifeline;perimeter=lifelinePerimeter;whiteSpace=wrap;html=1;container=0;collapsible=0;recursiveResize=0;outlineConnect=0;size=42;fillColor=${fill};strokeColor=${stroke};fontColor=#222222;fontSize=12;`, at[w] - BOX / 2, top, BOX, bottom - top);
  }
  p.cells.push(...rest);
  for (const [i, x, yy] of later) p.add(String(i), 'ellipse;html=1;fillColor=#1F3B64;strokeColor=#FFFFFF;fontColor=#FFFFFF;fontSize=10;fontStyle=1;spacing=0;', x - 10, yy - 10, 20, 20);
  y = bottom + 14;
  if (d.notes.length) {
    const rows = d.notes.map((t) => lines(t, width - 130, 5.9).length);
    const high = rows.reduce((a, b) => a + b, 0) * 15 + 16;
    p.add(d.notes.map((t) => `• ${bold(t)}`).join('<br>'), 'rounded=0;whiteSpace=wrap;html=1;align=left;verticalAlign=top;spacing=8;fillColor=#FFF9E5;strokeColor=#D6B656;fontSize=11;fontColor=#222222;', LEFT, y, width - 80, high);
    y += high + 14;
  }
  return p.xml(d.id, `${number} ${d.title}`, width, y);
}

// ---- pages ----

const VIEWER = `<script type="text/javascript">
//<![CDATA[
(function () {
  var box = document.querySelector('.mxgraph');
  var all = box.getAttribute('data-mxgraph');
  var links = Array.prototype.slice.call(document.querySelectorAll('nav a[href^="#"]'));
  function show() {
    var at = links.findIndex(function (a) { return a.getAttribute('href') === location.hash; });
    var config = JSON.parse(all);
    config.page = Math.max(0, at);
    links.forEach(function (a, i) { if (i === config.page) a.setAttribute('aria-current', 'page'); else a.removeAttribute('aria-current'); });
    var fresh = document.createElement('div');
    fresh.className = 'mxgraph';
    fresh.setAttribute('data-mxgraph', JSON.stringify(config));
    box.parentNode.replaceChild(fresh, box);
    box = fresh;
    window.GraphViewer.createViewerForElement(box);
    document.querySelector('main').scrollTo(0, 0);
  }
  // The copy that scripts/fetch-diagrams.sh keeps for the app comes first, so that these pages work without the internet.
  function load(from) {
    var s = document.createElement('script');
    s.onload = show;
    s.onerror = function () { if (from.length > 1) load(from.slice(1)); else document.getElementById('sorry').hidden = false; };
    s.src = from[0];
    document.head.appendChild(s);
  }
  window.onDrawioViewerLoad = function () {};
  load(['../../packages/ui/public/diagrams/viewer-static.min.js', 'https://viewer.diagrams.net/js/viewer-static.min.js']);
  window.addEventListener('hashchange', show);
})();
//]]>
</script>`;
const STYLE = `<style type="text/css">
* { box-sizing: border-box } body { margin: 0; font: 14px/1.45 Helvetica, Arial, sans-serif; color: #222; background: #fff; display: flex; height: 100vh }
nav { width: 270px; flex: none; overflow-y: auto; border-right: 1px solid #ddd; padding: 14px 10px 30px; background: #fafafa }
nav b { display: block; margin: 0 8px 8px } nav a { display: block; padding: 5px 8px; border-radius: 6px; color: #1F3B64; text-decoration: none }
nav a:hover { background: #eef2f8 } nav a[aria-current] { background: #1F3B64; color: #fff } nav .home { margin-bottom: 10px; text-decoration: underline }
main { flex: 1; overflow: auto; padding: 14px } .mxgraph { max-width: 100%; border: 1px solid transparent }
.plain { display: block; height: auto; max-width: 1180px; margin: 0 auto; padding: 24px } table { border-collapse: collapse; width: 100%; margin: 8px 0 26px }
th, td { border-bottom: 1px solid #ddd; padding: 6px 8px; text-align: left; vertical-align: top } td.yes, th.app { text-align: center } a { color: #1F3B64 }
@media (max-width: 760px) { body { display: block; height: auto } nav { width: auto; max-height: 40vh } }
</style>`;
const page = (title, body, extra = '') => `<!DOCTYPE html>
<!-- Made by scripts/architecture.mjs from the text in docs/architecture/source. Open it in a browser, or in draw.io with File, Open. -->
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1"/>
<title>${esc(title)}</title>
${STYLE}
</head>
<body${extra}>
${body}
</body>
</html>
`;
function graph(title, diagrams, list) {
  const file = `<mxfile host="app.diagrams.net" type="device" pages="${diagrams.length}">${diagrams.join('')}</mxfile>`;
  const config = { highlight: '#1F3B64', nav: true, resize: true, toolbar: 'zoom layers tags lightbox', 'toolbar-nohide': true, edit: '_blank', xml: file };
  return page(title, `${list}
<main>
<div class="mxgraph" style="max-width:100%;" data-mxgraph="${esc(JSON.stringify(config))}"></div>
<p id="sorry" hidden="hidden">The draw.io viewer could not be loaded. Run scripts/fetch-diagrams.sh once, or open this file in draw.io.</p>
</main>
${VIEWER}`);
}

// ---- the overview: diagrams on the left, what they mean on the right ----

function overview() {
  const v = JSON.parse(readFileSync(join(HOME, 'source', 'overview.json'), 'utf8'));
  const p = new Page();
  const [W, SIDE, SX] = [1130, 560, 1190];
  p.text(`<b>${esc(v.title)}</b>`, 40, 18, 1100, 34, 'fontSize=24;');
  p.text(esc(v.what), 40, 54, 1700, 22, 'fontSize=13;');
  let lx = 40;
  for (const [k, name] of Object.entries(v.legend)) {
    p.add(esc(name), `rounded=1;whiteSpace=wrap;html=1;fontSize=11;fontColor=#222222;fillColor=${LOOK[k][0]};strokeColor=${LOOK[k][1]};`, lx, 84, 150, 22);
    lx += 160;
  }
  let y = 124;
  for (const [i, part] of v.parts.entries()) {
    const points = part.points.map((t) => lines(t, SIDE - 62, 6).length);
    const need = 46 + points.reduce((a, b) => a + b * 16 + 9, 0);
    const high = Math.max(part.high + 46, need + 10);
    p.add('', 'rounded=0;html=1;fillColor=#FFFFFF;strokeColor=#BBBBBB;', 40, y, W, high);
    p.add('', 'rounded=0;html=1;fillColor=#FCFCFC;strokeColor=#BBBBBB;', SX, y, SIDE, high);
    p.text(`<b>${i + 1}. ${esc(part.title)}</b>`, 54, y + 10, W - 40, 24, 'fontSize=16;');
    p.text(`<b>${esc(part.side)}</b>`, SX + 14, y + 10, SIDE - 28, 24, 'fontSize=15;');
    const oy = y + 40;
    for (const g of part.groups ?? []) p.add(`<b>${esc(g.name)}</b>`, `rounded=1;arcSize=2;whiteSpace=wrap;html=1;verticalAlign=top;align=left;spacingLeft=8;fontSize=12;fontColor=#444444;dashed=1;fillColor=${g.fill ?? '#FAFAFA'};strokeColor=#999999;`, 40 + g.at[0], oy + g.at[1], g.at[2], g.at[3]);
    const cell = {}; const spot = {};
    for (const b of part.boxes) {
      const [fill, stroke] = LOOK[b.kind];
      const [x, yy, w, h] = [40 + b.at[0], oy + b.at[1], b.at[2], b.at[3]];
      cell[b.id] = p.add(`<b>${esc(b.name)}</b>${b.about ? `<br><font style="font-size:11px">${esc(b.about)}</font>` : ''}`, `${b.kind === 'store' ? 'shape=cylinder3;boundedLbl=1;size=8;' : 'rounded=1;arcSize=8;'}whiteSpace=wrap;html=1;fontSize=12;fontColor=#222222;fillColor=${fill};strokeColor=${stroke};`, x, yy, w, h);
      spot[b.id] = [x, yy, w, h];
    }
    const tags = [];
    for (const l of part.links) {
      if (!spot[l.from] || !spot[l.to]) throw new Error(`overview.json: ${l.from} to ${l.to}`);
      const end = (id, [fx, fy]) => [spot[id][0] + spot[id][2] * fx, spot[id][1] + spot[id][3] * fy];
      const pts = [end(l.from, l.out), ...(l.via ?? []).map(([x, yy]) => [40 + x, oy + yy]), end(l.to, l.in)];
      p.line('', `html=1;rounded=1;strokeColor=#444444;endArrow=block;endFill=1;${l.both ? 'startArrow=block;startFill=1;' : ''}${l.dashed ? 'dashed=1;' : ''}exitX=${l.out[0]};exitY=${l.out[1]};entryX=${l.in[0]};entryY=${l.in[1]};exitDx=0;exitDy=0;entryDx=0;entryDy=0;`, pts, cell[l.from], cell[l.to]);
      if (l.n) { const k = l.tag ?? 0; const [a, b] = [pts[k], pts[k + 1]]; const t = l.t ?? 0.5; tags.push([l.n, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]); }
    }
    for (const [id, n] of Object.entries(part.numbers ?? {})) tags.push([n, spot[id][0], spot[id][1]]);
    const seen = new Set(tags.map((t) => t[0]));
    part.points.forEach((_, k) => { if (!seen.has(k + 1)) throw new Error(`overview.json: ${part.title}: ${k + 1} is not in the picture`); });
    if (seen.size !== part.points.length) throw new Error(`overview.json: ${part.title}: a number has no explanation`);
    const dot = (n, x, yy) => p.add(String(n), 'ellipse;html=1;fillColor=#1F3B64;strokeColor=#FFFFFF;fontColor=#FFFFFF;fontSize=11;fontStyle=1;spacing=0;', x - 11, yy - 11, 22, 22);
    tags.forEach((t) => dot(...t));
    let py = y + 46;
    part.points.forEach((t, k) => { dot(k + 1, SX + 25, py + 9); p.text(bold(t).replace(/\*([^*]+)\*/g, '<b>$1</b>'), SX + 44, py, SIDE - 58, points[k] * 16, 'fontSize=12;spacing=0;'); py += points[k] * 16 + 9; });
    y += high + 22;
  }
  return p.xml('hld', 'High-level design', SX + SIDE + 40, y + 10);
}

// ---- everything together ----

const APPS = { web: 'Web app', phone: 'Phone', desktop: 'Desktop', cli: 'Command line', tui: 'Terminal app', vscode: 'VS Code', other: 'Other AI apps', engine: 'Engine' };
const files = readdirSync(join(HOME, 'source')).filter((f) => /^\d\d-.+\.txt$/.test(f)).sort();
const out = {};
const rows = [];
const ids = new Set();
files.forEach((f, i) => {
  const list = read(f);
  const name = `lld-${f.replace('.txt', '.html')}`;
  const title = readFileSync(join(HOME, 'source', f), 'utf8').split('\n')[0].replace(/^#\s*/, '');
  list.forEach((d) => { if (ids.has(d.id)) throw new Error(`${d.id} exists twice`); ids.add(d.id); d.apps.forEach((a) => { if (!APPS[a]) throw new Error(`${f}: there is no app ${a}`); }); });
  const nav = `<nav aria-label="Diagrams"><a class="home" href="index.html">All diagrams</a><b>${i + 1}. ${esc(title)}</b>${list.map((d, k) => `<a href="#${d.id}">${i + 1}.${k + 1} ${esc(d.title)}</a>`).join('')}</nav>`;
  out[name] = graph(`${title}: low-level design`, list.map((d, k) => draw(d, `${i + 1}.${k + 1}`)), nav);
  rows.push(`<h2>${i + 1}. <a href="${name}">${esc(title)}</a></h2>
<table><thead><tr><th>Use case</th><th>What happens</th>${Object.values(APPS).map((a) => `<th class="app">${a}</th>`).join('')}</tr></thead><tbody>
${list.map((d, k) => `<tr><td><a href="${name}#${d.id}">${i + 1}.${k + 1} ${esc(d.title)}</a></td><td>${esc(d.what).replace(/`([^`]+)`/g, '<code>$1</code>')}</td>${Object.keys(APPS).map((a) => `<td class="yes">${d.apps.includes(a) ? '●' : ''}</td>`).join('')}</tr>`).join('\n')}
</tbody></table>`);
});
out['hld.html'] = graph('Eomara AI: high-level design', [overview()], '<nav aria-label="Diagrams"><a class="home" href="index.html">All diagrams</a><a href="#hld">High-level design</a></nav>');
out['index.html'] = page('Eomara AI: architecture diagrams', `<h1>Eomara AI: architecture diagrams</h1>
<p><a href="hld.html"><b>High-level design</b></a>: the whole system on one page, with the explanation on the right.</p>
<p>The low-level design has one numbered sequence diagram for each use case, ${ids.size} in all. A dot says in which app a person meets it.
Every page is also a draw.io file: open it there with File, Open. The text that they are made from is in <code>docs/architecture/source</code>; after a change, run <code>node scripts/architecture.mjs</code>.</p>
${rows.join('\n')}`, ' class="plain"');

const check = process.argv.includes('--check');
let old = 0;
mkdirSync(HOME, { recursive: true });
for (const [name, text] of Object.entries(out)) {
  const at = join(HOME, name);
  let was = '';
  try { was = readFileSync(at, 'utf8').replace(/\r\n/g, '\n'); } catch { /* a new one */ }
  if (was === text) continue;
  old++;
  if (!check) writeFileSync(at, text);
}
if (check && old) { console.error(`${old} pages do not fit the text. Run: node scripts/architecture.mjs`); process.exit(1); }
console.log(`${Object.keys(out).length} pages, ${ids.size} use cases${check ? ', all current' : `, ${old} written`}`);
