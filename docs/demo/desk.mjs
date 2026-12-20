#!/usr/bin/env node
// Films the case desk: the real page of `ea mcp --decide`, on a public case of
// workbench/ (a metro train's air compressor, MetroPT-3), used with a real mouse in the stand-in host of ea/desk/harness.mjs. Nothing on the
// page is redrawn for the film; around it stand the person's message, the captions and an end card.
//
//   node docs/demo/desk.mjs OUT.mp4 [--lang en|ko] [--fps 30]     the silent film
//   node docs/demo/desk.mjs OUT.png --still [--lang en|ko]        the page alone, for the README
//
// EA_BIN names a built ea, else cargo builds it. Needs ffmpeg and Playwright (MX_PLAYWRIGHT_FROM
// names a folder to load it from).
import { createRequire } from 'node:module';
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const args = process.argv.slice(2);
const option = (name, other) => (args.includes(name) ? args[args.indexOf(name) + 1] : other);
const out = args[0], lang = option('--lang', 'en'), FPS = Number(option('--fps', '30')), still = args.includes('--still');
if (!out || out.startsWith('--')) { console.error('usage: node docs/demo/desk.mjs OUT.mp4|OUT.png [--lang en|ko] [--fps 30] [--still]'); process.exit(2); }

const WORDS = {
  en: {
    ask: 'What do I need to do today?', made: 'Public data example: a metro train\'s air compressor\nMetroPT-3, INESC TEC / University of Porto, CC BY 4.0',
    caps: ['An analysis ends with a question the data cannot answer.', 'Ask, and what only you can answer comes first.', 'Look at any day on the chart.', 'See what each answer would change.', 'The rest the agent decided. Overrule it where you disagree.', 'Draw the line where you would want a call.', 'Your answers are kept with the case.'],
    end: ['Case desk', 'engineer-ontology 0.6.0', 'The page in Claude Desktop and T3 Code, text in a terminal. Tried on macOS'],
  },
  ko: {
    ask: '오늘 내가 할 일이 뭐지?', made: '공개 데이터 예제: 전동차 공기압축기\nMetroPT-3, INESC TEC·포르투 대학교, CC BY 4.0',
    caps: ['분석이 끝나도, 데이터로는 답할 수 없는 질문이 남습니다.', '물어보면, 나만 답할 수 있는 질문부터 나옵니다.', '점을 고르면 그날의 내용이 나옵니다.', '답마다 무엇이 달라지는지 보입니다.', '나머지는 AI가 정했습니다. 생각이 다르면 바꿉니다.', '연락을 받고 싶은 높이로 선을 끕니다.', '내 답은 사례와 함께 남습니다.'],
    end: ['케이스 데스크', 'engineer-ontology 0.6.0', 'Claude Desktop과 T3 Code에서는 화면으로, 터미널에서는 글로 (macOS에서 시험)'],
  },
}[lang];

function playwright() {
  const anchors = process.env.MX_PLAYWRIGHT_FROM ? [process.env.MX_PLAYWRIGHT_FROM] : [];
  const roots = ['/opt/local/lib/node_modules', '/opt/homebrew/lib/node_modules', '/usr/local/lib/node_modules'];
  for (const root of roots) for (const name of ['@playwright/cli', 'playwright', 'playwright-core']) anchors.push(path.join(root, name, 'package.json'));
  for (const anchor of anchors) for (const name of ['playwright-core', 'playwright']) { try { return createRequire(anchor)(name); } catch { /* the next one */ } }
  throw new Error('Playwright not found; set MX_PLAYWRIGHT_FROM');
}
function chromium() {
  const cache = process.env.PLAYWRIGHT_BROWSERS_PATH || path.join(os.homedir(), 'Library/Caches/ms-playwright');
  const found = (fs.existsSync(cache) ? fs.readdirSync(cache) : []).filter((name) => /^chromium_headless_shell-\d+$/.test(name)).sort((a, b) => b.split('-').pop() - a.split('-').pop());
  for (const name of found) for (const folder of fs.readdirSync(path.join(cache, name))) { const file = path.join(cache, name, folder, 'chrome-headless-shell'); if (fs.existsSync(file)) return file; }
  return undefined;
}

const work = fs.mkdtempSync(path.join(os.tmpdir(), 'desk-film-'));
const books = path.join(work, 'books'), stage = path.join(work, 'stage.html');
fs.cpSync(path.join(ROOT, 'workbench'), books, { recursive: true });
execFileSync('node', [path.join(ROOT, 'ea/desk/harness.mjs'), books, stage, ...(still ? ['2026-11-23-metropt3-compressor'] : []), '--bare', ...(lang === 'ko' ? ['--ko'] : [])], { stdio: 'ignore' });

const browser = await playwright().chromium.launch({ executablePath: chromium() });
const page = await browser.newPage({ viewport: still ? { width: 860, height: 1000 } : { width: 1920, height: 1080 }, deviceScaleFactor: still ? 2 : 1, colorScheme: 'light' });
await page.goto(pathToFileURL(stage).href);
await page.waitForTimeout(800);
const desk = page.frameLocator('#frame');
if (still) {
  await page.locator('#frame').screenshot({ path: out });
  await browser.close(); fs.rmSync(work, { recursive: true });
  process.exit(0);
}

await page.addStyleTag({ content: `
  body { max-width: none; margin: 0; overflow: hidden; background: #F3EDDF; color: #1B1916; font-family: Pretendard, "Apple SD Gothic Neo", "Helvetica Neue", sans-serif; word-break: keep-all; }
  #log { display: none; } #cur, #end { pointer-events: none; }
  #cap { position: fixed; left: 96px; top: 0; bottom: 0; width: 500px; display: flex; align-items: center; font-size: 52px; line-height: 1.28; text-wrap: balance; font-weight: 600; letter-spacing: -0.01em; }
  #made { position: fixed; left: 96px; bottom: 64px; width: 520px; font-size: 20px; line-height: 1.5; white-space: pre-line; color: #3A3733; }
  #view { position: fixed; left: 680px; top: 0; width: 1240px; height: 1080px; overflow: hidden; border-left: 1px solid #D6D2C6; }
  #cam { position: absolute; left: 60px; top: 0; width: 860px; transform-origin: 0 0; }
  #msg { width: fit-content; margin: 0 0 28px auto; padding: 14px 20px; border-radius: 18px; background: #E5E1D6; font-size: 20px; min-height: 26px; }
  #cam iframe { width: 860px; }
  #cur { position: fixed; left: 0; top: 0; width: 34px; z-index: 5; }
  #end { position: fixed; inset: 0; z-index: 9; background: #F3EDDF; opacity: 0; padding: 0 160px; display: flex; flex-direction: column; justify-content: center; }
  #end b { font-size: 104px; font-weight: 700; letter-spacing: -0.02em; } #end span { font-size: 42px; margin-top: 20px; } #end i { font-style: normal; font-size: 34px; margin-top: 72px; color: #23438E; } #end small { font-size: 28px; margin-top: 18px; color: #3A3733; }` });
await page.evaluate(({ made, end }) => {
  // Moving the frame in the document loads it again: hence the wait after this.
  const add = (id, inside = '') => { const box = document.createElement('div'); box.id = id; box.innerHTML = inside; document.body.append(box); return box; };
  add('cap'); add('made').textContent = made;
  const view = add('view', '<div id="cam"><div id="msg"></div></div>');
  view.querySelector('#cam').append(document.getElementById('frame'));
  add('cur', '<svg viewBox="0 0 24 24"><path d="M4 2l15 12-7 1 4 7-3 1-4-7-5 5z" fill="#1B1916" stroke="#F3EDDF" stroke-width="1.5"/></svg>');
  const card = add('end', '<b></b><span></span><i>github.com/ie-on-ai/engineer-ontology</i><small></small>');
  card.querySelector('b').textContent = end[0]; card.querySelector('span').textContent = end[1]; card.querySelector('small').textContent = end[2];
}, WORDS);
await page.waitForTimeout(1200);

const encoder = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'mjpeg', '-i', '-', '-c:v', 'libx264', '-crf', '17', '-preset', 'slow', '-pix_fmt', 'yuv420p', '-vf', 'setsar=1', '-movflags', '+faststart', '-map_metadata', '-1', '-fflags', '+bitexact', out], { stdio: ['pipe', 'inherit', 'inherit'] });
const ended = new Promise((resolve, reject) => encoder.on('close', (code) => (code ? reject(new Error(`ffmpeg ${code}`)) : resolve())));
const state = { x: 1500, y: 1200, scale: 1.1, top: 60, cap: 0, shown: 0, frame: 0, end: 0, typed: 0 };
let frames = 0;
async function picture() {
  await page.evaluate(({ s, caps, ask }) => {
    const $ = (id) => document.getElementById(id);
    $('cam').style.transform = `translateY(${s.top}px) scale(${s.scale})`;
    $('cur').style.transform = `translate(${s.x - 5}px, ${s.y - 3}px)`;
    $('cap').textContent = caps[s.cap]; $('cap').style.opacity = s.shown;
    $('msg').textContent = ask.slice(0, Math.round(ask.length * s.typed)); $('msg').style.opacity = s.typed ? 1 : 0;
    $('frame').style.opacity = s.frame; $('end').style.opacity = s.end;
  }, { s: state, caps: WORDS.caps, ask: WORDS.ask });
  const shot = await page.screenshot({ type: 'jpeg', quality: 96 });
  frames += 1;
  if (!encoder.stdin.write(shot)) await new Promise((resolve) => encoder.stdin.once('drain', resolve));
}
const ease = (t) => t * t * (3 - 2 * t);
/** Moves the named values to `to` over `seconds`; the mouse itself follows x and y. */
async function go(seconds, to = {}, along = null) {
  const from = { ...state }, count = Math.max(1, Math.round(seconds * FPS));
  for (let n = 1; n <= count; n += 1) {
    const t = ease(n / count);
    for (const key of Object.keys(to)) state[key] = from[key] + (to[key] - from[key]) * t;
    if ('x' in to || 'y' in to) await page.mouse.move(state.x, state.y);
    if (along) await along(t);
    await picture();
  }
}
async function say(index) { await go(0.25, { shown: 0 }); state.cap = index; await go(0.35, { shown: 1 }); }
async function at(where, dx = 0.5, dy = 0.5) { const box = await where.boundingBox(); return { x: box.x + box.width * dx, y: box.y + box.height * dy }; }
async function press(where, dx, dy) { await go(0.7, await at(where, dx, dy)); await page.mouse.click(state.x, state.y); await page.waitForTimeout(120); await go(0.15); }

const choice = (n) => desk.locator('label.choice').nth(n);
await go(0.5, { shown: 1 });
await go(1.3, { typed: 1 });
await go(1.2);
await say(1);
await go(0.6, { frame: 1 });
await go(2.4);
// The list: the first button opens the question that only a person can answer.
await press(desk.locator('#cases button').first()); await page.waitForTimeout(500);
await say(2);
await go(0.9, { scale: 1.36, top: -70 });
const spots = await desk.locator('#dots > *').evaluateAll((all) => all.map((one) => { const b = one.getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2, w: b.width }; }));
const frameBox = await page.locator('#frame').boundingBox();
const k = frameBox.width / 860;
const high = spots.filter((s) => s.w > 7).sort((a, b) => a.x - b.x);
for (const spot of [high[3], high[5]]) { await go(0.8, { x: frameBox.x + spot.x * k, y: frameBox.y + spot.y * k }); await page.mouse.click(state.x, state.y); await page.waitForTimeout(120); await go(1.2); }
await go(0.8, { scale: 1.08, top: 0 });
await say(3);
// The answer saved here is the honest one for public data: nobody can say.
await press(choice(0), 0.1); await go(1.4);
await press(choice(1), 0.1); await go(1.2);
await press(choice(2), 0.1); await go(1.2);
await say(4);
await go(0.8, { top: -150 });
await press(desk.locator('#others button').first()); await page.waitForTimeout(200); await go(0.8, { top: 0 }); await go(0.8);
await say(5);
const grip = await at(desk.locator('#handle'));
await go(0.8, grip); await page.mouse.down();
await go(1.3, { y: grip.y - 62 }); await go(0.5); await go(0.6, { y: grip.y - 40 });
await page.mouse.up(); await go(0.9);
await press(choice(0), 0.1); await go(0.8);
await say(6);
await press(desk.locator('#save')); await page.waitForTimeout(400); await go(2.6);
await go(0.6, { end: 1 }); await go(3.2);
encoder.stdin.end(); await ended;
console.log(`wrote ${out}: ${(frames / FPS).toFixed(1)} s; saved: ${JSON.stringify(await page.evaluate(() => window.saves.at(-1)?.answers))}`);
await browser.close(); fs.rmSync(work, { recursive: true });
