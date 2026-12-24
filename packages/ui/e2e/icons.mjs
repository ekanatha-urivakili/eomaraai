// Draws every logo and icon of the project from the shapes in this file: the web app, the VS Code extension and the desktop app.
// Run it in packages/ui after a change here: node e2e/icons.mjs
import { chromium } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(fileURLToPath(import.meta.url), '../../../..');
const web = join(root, 'packages/ui/public/icons');
const code = join(root, 'apps/vscode/media');
const desktop = join(root, 'apps/desktop/src-tauri/icons');

// ---- The mark, on a grid of 1440 with its middle at 720,720 ----

const round = (n) => +n.toFixed(1);
/** A smooth line through points. */
function line(points, start = 'M') {
  let d = start + points[0].join(' ');
  for (let i = 0; i < points.length - 1; i++) {
    const [b, c] = [points[i], points[i + 1]];
    const [a, e] = [points[i - 1] ?? b, points[i + 2] ?? c];
    d += 'C' + [b[0] + (c[0] - a[0]) / 6, b[1] + (c[1] - a[1]) / 6, c[0] - (e[0] - b[0]) / 6, c[1] - (e[1] - b[1]) / 6, c[0], c[1]].map(round).join(' ');
  }
  return d;
}
const back = (points) => [...points].reverse();

// The lower left arm of the orbit. The other arm is the same shape, turned by half a circle.
const OUTSIDE = [[700, 575], [652, 592], [560, 632], [450, 692], [345, 775], [256, 876], [212, 965], [199, 1040], [210, 1092], [240, 1134], [288, 1159], [345, 1167], [410, 1156], [496, 1122], [556, 1093]];
const INSIDE = [[700, 662], [652, 680], [560, 722], [462, 787], [356, 888], [305, 965], [279, 1022], [277, 1055], [286, 1082], [306, 1116], [340, 1136], [384, 1140], [440, 1130], [496, 1112], [556, 1093]];
const FOLD = [[700, 614], [650, 632], [560, 674], [460, 733], [360, 817], [290, 910], [247, 1005], [240, 1055], [252, 1102], [288, 1138], [340, 1154], [410, 1147], [496, 1118], [556, 1093]];
const ARM = line(OUTSIDE) + line(back(INSIDE), 'L') + 'Z';
const ARM_LIGHT = line(OUTSIDE) + line(back(FOLD), 'L') + 'Z';
const ARM_SHINE = line(FOLD.slice(0, 7));
const FAR = line([[284, 1076], [312, 1090], [352, 1094], [416, 1083], [500, 1048]]) + 'L570 1088' + line([[556, 1093], [496, 1114], [440, 1132], [384, 1141], [340, 1137], [306, 1117], [284, 1076]], 'L') + 'Z';
const TURN = 'rotate(180 720.5 719.5)';

// The ring: from the cut under the right arm over the top and the left side to the round end.
const RING = 'M1060 510A400 400 0 1 0 1062 930C1070 905 1062 885 1045 867C1034 854 1019 847 1002 847C986 847 974 853 965 862C957 870 950 879 942 890A274 274 0 1 1 972 616C1010 590 1040 555 1060 510Z';
const REST = 'M1055 500A400 400 0 0 1 1062 930C1070 905 1062 885 1045 867C1034 854 1019 847 1002 847C986 847 974 853 965 862A274 274 0 0 0 965 600Z';
const EDGE = [[346, 578], [395, 512], [460, 452], [560, 405], [670, 391], [785, 413], [860, 458], [915, 515], [955, 578]];
const EDGE_LIGHT = [[346, 578], [395, 502], [460, 438], [560, 386], [670, 371], [785, 394], [860, 440], [915, 502], [955, 578]];
const TOP = line(EDGE) + 'L972 616C1010 590 1040 555 1060 510A400 400 0 0 0 346 578Z';
const TOP_SHINE = line(EDGE) + line(back(EDGE_LIGHT), 'L') + 'Z';
const FOOT = [[486, 862], [500, 897], [525, 940], [585, 990], [670, 1036], [775, 1056], [885, 1040], [985, 984], [1064, 910]];
const FOOT_LIGHT = [[486, 862], [493, 897], [510, 940], [575, 1003], [660, 1052], [785, 1077], [910, 1056], [1010, 993], [1064, 910]];
const LOW = line(FOOT) + 'C1062 893 1056 880 1045 867C1034 854 1019 847 1002 847C986 847 974 853 965 862C957 870 950 879 942 890A274 274 0 0 1 486 862Z';
const LOW_SHINE = line(FOOT) + line(back(FOOT_LIGHT), 'L') + 'Z';
const SHADE = 'M300 748C345 705 395 672 470 640L640 600V740L470 840C440 862 415 890 388 930L330 930Z';

const THEMES = {
  light: { rest: ['#8db3f3', '#bfd4f0', '#cddcf4'], far: ['#7189da', '#b4c5f1'], shade: ['#2c55b5', .72], word: '#0f172a', line: '#475569', tile: ['#ffffff', '#fcfdff', '#eff3f9'], rim: ['#ffffff', '#e9eef5', '#d9e1ec'], glow: .3 },
  dark: { rest: ['#3355ae', '#26306a', '#2c2a5e'], far: ['#33469c', '#2f4a8c'], shade: ['#2a4a9f', .72], word: '#ffffff', line: '#8794a8', tile: ['#1f3063', '#1a1548', '#3d1557'], rim: ['#5a6ca4', '#3c3580', '#5d2f7e'], glow: .45 },
};

function mark(theme, id) {
  const t = THEMES[theme];
  const stops = (list) => list.map(([at, color, opacity = 1]) => `<stop offset="${at}" stop-color="${color}"${opacity < 1 ? ` stop-opacity="${opacity}"` : ''}/>`).join('');
  const linear = (name, [x1, y1, x2, y2], ...list) => `<linearGradient id="${id}-${name}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${stops(list)}</linearGradient>`;
  const radial = (name, [cx, cy, r], ...list) => `<radialGradient id="${id}-${name}" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${r}">${stops(list)}</radialGradient>`;
  const fill = (d, name, more = '') => `<path fill="url(#${id}-${name})" d="${d}"${more}/>`;
  const defs = [
    linear('ring', [400, 470, 1000, 1080], [0, '#3f8af8'], [.2, '#3784ec'], [.5, '#3868fc'], [.68, '#4f74fc'], [.85, '#7f69f5'], [1, '#b06ff4']),
    linear('band', [380, 600, 945, 540], [0, '#3784ec', 0], [.3, '#3476f6'], [.6, '#2d60ec'], [1, '#1b55dc']),
    linear('top', [560, 340, 1010, 600], [0, '#22f0fb'], [.6, '#21e0f6'], [.8, '#33bdef'], [1, '#3c90e0']),
    linear('topshine', [346, 578, 955, 578], [0, '#2cecfa'], [.5, '#83f1fb'], [.8, '#4df0f7'], [1, '#2fd0f2']),
    linear('low', [490, 900, 1040, 880], [0, '#2f3da2'], [.3, '#4b3dba'], [.55, '#6d3ccb'], [1, '#8447dc']),
    linear('lowshine', [470, 830, 1064, 960], [0, '#4f7dfa'], [.25, '#7d9cff'], [.5, '#a5a5fd'], [.72, '#c08afb'], [1, '#9a55ee']),
    linear('rest', [1010, 560, 1060, 860], ...t.rest.map((c, i) => [[0, .45, 1][i], c])),
    linear('far', [290, 1100, 560, 1070], [0, t.far[0]], [1, t.far[1]]),
    linear('left', [660, 610, 260, 1150], [0, '#58d3f0'], [.25, '#45baf8'], [.5, '#46a0f6'], [.75, '#4180fa'], [1, '#456cf7']),
    linear('leftin', [660, 660, 280, 1120], [0, '#50cdf8'], [.3, '#3f9ff6'], [.6, '#3a70fa'], [.85, '#3c5ff5'], [1, '#4157d8']),
    linear('leftshine', [690, 617, 262, 960], [0, '#83efff'], [.6, '#7cdcfc'], [.85, '#6cabff', .8], [1, '#5a92fc', 0]),
    linear('right', [660, 610, 260, 1150], [0, '#7873f0'], [.3, '#7c69ee'], [.6, '#976af0'], [.85, '#9c57ec'], [1, '#9558e4']),
    linear('rightin', [660, 660, 280, 1120], [0, '#7478fb'], [.35, '#6a65f6'], [.7, '#7e59ea'], [1, '#6a4fdc']),
    linear('rightshine', [690, 617, 262, 960], [0, '#8598fb'], [.35, '#a9bbfa'], [.75, '#bfabfc'], [1, '#a272f4', 0]),
    radial('glow1', [721, 607, 160], [.45, '#3fd8f5', t.glow], [.7, '#3fd8f5', t.glow / 3], [1, '#3fd8f5', 0]),
    radial('glow2', [720, 832, 160], [.45, '#7a62f5', t.glow], [.7, '#7a62f5', t.glow / 3], [1, '#7a62f5', 0]),
    radial('dot1', [721, 607, 74], [0, '#c4fffe'], [.36, '#b6fcfe'], [.42, '#86f4fb'], [.55, '#80effc'], [.6, '#55cef8'], [1, '#50cbf5']),
    radial('dot2', [720, 832, 74], [0, '#b0fbfd'], [.3, '#a8effd'], [.62, '#8f9cf8'], [.75, '#7f78f6'], [1, '#7a70f4']),
    `<clipPath id="${id}-clip"><path d="${RING}"/></clipPath>`,
  ].join('');
  const arm = (side) => fill(ARM, side + 'in') + fill(ARM_LIGHT, side) + `<path fill="none" stroke="url(#${id}-${side}shine)" stroke-width="18" d="${ARM_SHINE}"/>`;
  return `<defs>${defs}</defs>`
    + `<circle cx="721" cy="607" r="160" fill="url(#${id}-glow1)"/><circle cx="720" cy="832" r="160" fill="url(#${id}-glow2)"/>`
    + fill(REST, 'rest') + fill(FAR, 'far') + fill(FAR, 'far', ` transform="${TURN}"`)
    + fill(RING, 'ring') + `<g clip-path="url(#${id}-clip)">${fill('M330 600L346 578' + line(EDGE).slice(line(EDGE).indexOf('C')) + 'L955 620H440V690H330Z', 'band')}<path fill="${t.shade[0]}" fill-opacity="${t.shade[1]}" d="${SHADE}"/></g>`
    + fill(TOP, 'top') + fill(TOP_SHINE, 'topshine') + fill(LOW, 'low') + fill(LOW_SHINE, 'lowshine')
    + arm('left') + `<g transform="${TURN}">${arm('right')}</g>`
    + `<circle cx="721" cy="607" r="74" fill="url(#${id}-dot1)"/><circle cx="720" cy="832" r="74" fill="url(#${id}-dot2)"/>`;
}

/** One colour, with gaps where the arms cross the ring. It reads at 16 pixels and takes the colour of a menu bar or an editor. */
function plain(color) {
  const arm = line(OUTSIDE) + 'L570 1088L500 1040' + line([[500, 1048], [416, 1080], [340, 1088], [288, 1072], [279, 1022], [305, 965], [356, 888], [462, 787], [560, 722], [652, 680], [700, 662]], 'L') + 'Z';
  const near = 'M180 180H1260V980H380V1260H180z', whole = 'M180 180h1080v1080H180z'; // `near` leaves out the end that is behind the ring
  const mask = (id, body) => `<mask id="${id}" maskUnits="userSpaceOnUse" x="180" y="180" width="1080" height="1080"><path fill="#fff" d="${whole}"/>${body}</mask>`;
  const both = (body) => body + `<g transform="${TURN}">${body}</g>`;
  return `<clipPath id="near"><path d="${near}"/></clipPath><clipPath id="end"><path d="M380 980H700V1260H380z"/></clipPath>`
    + mask('front', both(`<path clip-path="url(#near)" stroke="#000" stroke-width="56" d="${arm}"/>`))
    + mask('behind', '<circle clip-path="url(#end)" cx="720" cy="720" r="428"/>')
    + `<g fill="${color}"><path mask="url(#front)" d="${RING}"/>${both(`<path mask="url(#behind)" d="${arm}"/>`)}<circle cx="721" cy="607" r="78"/><circle cx="720" cy="832" r="78"/></g>`;
}

// ---- The pictures ----

const svg = (box, body, label) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${box}"${label ? ` role="img" aria-label="${label}"` : ''}>${body}</svg>\n`;
const CLOSE = '190 190 1061 1061'; // the mark without a margin
const slope = (id, colors) => `<linearGradient id="${id}" x1="0" y1="0" x2="1" y2="1">${colors.map((c, i) => `<stop offset="${i / 2}" stop-color="${c}"/>`).join('')}</linearGradient>`;
const scaled = (body, by) => (by === 1 ? body : `<g transform="translate(720 720) scale(${by}) translate(-720 -720)">${body}</g>`);

/** The app icon. `bleed` leaves the corners to the system, which cuts them itself. */
function tile(theme, { bleed = false, size = 1, id = theme[0] } = {}) {
  const t = THEMES[theme];
  const plate = bleed ? `<path fill="url(#${id}-tile)" d="M22 22h1396v1396H22z"/>`
    : `<rect x="33" y="33" width="1374" height="1374" rx="294" fill="url(#${id}-tile)" stroke="url(#${id}-rim)" stroke-width="22"/>`;
  return `<defs>${slope(id + '-tile', t.tile)}${bleed ? '' : slope(id + '-rim', t.rim)}</defs>${plate}${scaled(mark(theme, id), size)}`;
}
const TILE = '22 22 1396 1396';

/** The mark beside the name. The letters are lines too, so no font is needed. */
function lockup(theme) {
  const t = THEMES[theme];
  const name = 'M263 235A95 103 0 1 1 268.500 180H80M555 181A100 103 0 1 1 354 181A100 103 0 1 1 555 181M653.500 307V59M653.500 307V155C653.500 108 688 78 730.500 78S807 108 807 155V307M807 155C807 108 842 78 884.500 78S961.500 108 961.500 155V307'
    + 'M1255 59V307M1255 181A98.500 103 0 1 1 1058 181A98.500 103 0 1 1 1255 181M1363.500 307V165C1363.500 112 1392 81.500 1443 81.500H1468M1711.500 59V307M1711.500 181A98.500 103 0 1 1 1514.500 181A98.500 103 0 1 1 1711.500 181';
  const under = 'M61 544L111 394L161 544M78 491H143M212 404V534M337 544L387 394L437 544M354 491H419M575 441C566 424 550 413.500 529 413.500C500 413.500 480.500 436 480.500 469S500 524.500 529 524.500C557 524.500 576 506 576 477.500H533M708 413.500H637.500V524.500H708M637.500 468H703M762 534V404M762 408L847 530M847 534V404M897 413.500H996M946.500 413V534';
  return `<g transform="translate(-496 280) scale(.797) translate(-720 -722)">${mark(theme, 'm')}</g>`
    + `<path fill="none" stroke="${t.word}" stroke-width="56" d="${name}"/>`
    + `<clipPath id="caps"><path d="M40 404H1010V534H40z"/></clipPath><path clip-path="url(#caps)" fill="none" stroke="${t.line}" stroke-width="19" d="${under}"/>`;
}

for (const folder of [web, code, desktop]) mkdirSync(folder, { recursive: true });
const art = {
  // An installed app has one icon for both themes, and the dark tile stands out on both.
  app: svg(TILE, tile('dark')),
  // The bare mark on a light tab, and the dark tile on a dark one.
  favicon: svg(CLOSE, `<style>.d{display:none}@media(prefers-color-scheme:dark){.d{display:inline}.l{display:none}}</style><g class="l">${mark('light', 'l')}</g><g class="d" transform="translate(190 190) scale(.76) translate(-22 -22)">${tile('dark', { size: 1.14 })}</g>`),
  mono: svg(CLOSE, plain('#000')),
};
writeFileSync(join(web, 'favicon.svg'), art.favicon);
writeFileSync(join(web, 'logo-light.svg'), svg('-920 -80 2670 720', lockup('light'), 'Eomara AI Agent'));
writeFileSync(join(web, 'logo-dark.svg'), svg('-920 -80 2670 720', lockup('dark'), 'Eomara AI Agent'));
writeFileSync(join(code, 'icon.svg'), art.mono);

const browser = await chromium.launch({ channel: 'chrome' });
async function png(file, size, picture) {
  const page = await browser.newPage({ viewport: { width: size, height: size }, colorScheme: 'light' });
  await page.setContent(`<style>*{margin:0}svg{display:block;width:100vw;height:100vh}</style>${picture}`);
  await page.screenshot({ path: file, omitBackground: true });
  await page.close();
}
const work = mkdtempSync(join(tmpdir(), 'icons-'));
try {
  await png(join(web, 'favicon-16.png'), 16, art.favicon);
  await png(join(web, 'favicon-32.png'), 32, art.favicon);
  await png(join(web, 'icon-192.png'), 192, art.app);
  await png(join(web, 'icon-512.png'), 512, art.app);
  await png(join(web, 'maskable-512.png'), 512, svg(TILE, tile('dark', { bleed: true, size: .86 }))); // Android cuts a circle out of it
  await png(join(web, 'apple-touch-icon.png'), 180, svg(TILE, tile('light', { bleed: true })));
  await png(join(web, 'apple-touch-icon-dark.png'), 180, svg(TILE, tile('dark', { bleed: true })));
  await png(join(code, 'icon.png'), 256, art.app);
  await png(join(desktop, 'tray.png'), 44, svg('170 170 1100 1100', plain('#000')));
  // Tauri cuts its sizes from one picture. An icon of macOS has a margin around the tile, so its file comes from a second one.
  await png(join(work, 'tile.png'), 1024, art.app);
  await png(join(work, 'mac.png'), 1024, svg('-147.400 -147.400 1734.800 1734.800', tile('dark')));
  const tauri = (from, to) => execFileSync('npx', ['tauri', 'icon', join(work, from), '-o', to], { cwd: join(root, 'apps/desktop'), stdio: 'ignore' });
  tauri('tile.png', join(work, 'all'));
  tauri('mac.png', join(work, 'mac'));
  for (const name of ['32x32.png', '64x64.png', '128x128.png', '128x128@2x.png', 'icon.png', 'icon.ico', 'StoreLogo.png', ...[30, 44, 71, 89, 107, 142, 150, 284, 310].map((n) => `Square${n}x${n}Logo.png`)]) copyFileSync(join(work, 'all', name), join(desktop, name));
  copyFileSync(join(work, 'mac/icon.icns'), join(desktop, 'icon.icns'));
} finally {
  await browser.close();
  rmSync(work, { recursive: true });
}
