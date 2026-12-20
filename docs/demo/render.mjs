#!/usr/bin/env node
// render.mjs — turn a seek(t) page into an MP4 (optional motion blur) or a stills contact sheet.
//   node render.mjs page.html out.mp4 [fps=30] [subframes=1] [workers=4] [--lang en|ko]
//   node render.mjs page.html sheet.png --stills 0.5,1.2,3 [--lang en|ko]
// Audio is NOT synthesised here; a music bed is added separately (see the project notes).
import { createRequire } from 'node:module';
import { spawn, execFileSync } from 'node:child_process';
import { writeFileSync, mkdirSync, rmSync } from 'node:fs';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const rawArgs = process.argv.slice(2);
let lang = process.env.DEMO_LANG || '';
const pos = [];
for (let i = 0; i < rawArgs.length; i++) {
  if (rawArgs[i] === '--lang' && i + 1 < rawArgs.length) { lang = rawArgs[++i]; }
  else if (rawArgs[i].startsWith('--lang=')) { lang = rawArgs[i].slice(7); }
  else { pos.push(rawArgs[i]); }
}
const [html, out, a3 = '30', a4 = '1', a5 = '4'] = pos;
if (!html || !out) { console.log('usage: node render.mjs page.html out.mp4 [fps] [subframes] [workers] [--lang en|ko] | --stills t1,t2,... [--lang en|ko]'); process.exit(1); }
const run = (args) => new Promise((res, rej) => { const p = spawn('ffmpeg', args, { stdio: 'inherit' }); p.on('close', c => c ? rej(new Error('ffmpeg ' + c)) : res()); });

// playwright-core without a local npm install (reuse the global @playwright/cli, same as making-motion-explainers).
function loadPlaywright() {
  const anchors = [];
  if (process.env.MX_PLAYWRIGHT_FROM) anchors.push(process.env.MX_PLAYWRIGHT_FROM);
  const roots = ['/opt/local/lib/node_modules', '/opt/homebrew/lib/node_modules', '/usr/local/lib/node_modules'];
  try { roots.push(execFileSync('npm', ['root', '-g'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()); } catch {}
  for (const r of roots) for (const p of ['@playwright/cli', 'playwright', 'playwright-core', '@playwright/test'])
    anchors.push(path.join(r, p, 'package.json'));
  for (const anchor of anchors) {
    if (!fs.existsSync(path.dirname(anchor))) continue;
    const req = createRequire(anchor);
    for (const name of ['playwright-core', 'playwright']) { try { return req(name); } catch {} }
  }
  throw new Error('playwright-core not found; set MX_PLAYWRIGHT_FROM');
}
function findChromium() {
  if (process.env.MX_CHROMIUM) return process.env.MX_CHROMIUM;
  const cache = process.env.PLAYWRIGHT_BROWSERS_PATH || path.join(os.homedir(), 'Library/Caches/ms-playwright');
  if (!fs.existsSync(cache)) return null;
  const arch = process.arch === 'arm64' ? 'arm64' : 'x64';
  const rev = d => Number(d.split('-').pop());
  const dirs = fs.readdirSync(cache);
  const shells = dirs.filter(d => /^chromium_headless_shell-\d+$/.test(d)).sort((x, y) => rev(y) - rev(x));
  for (const d of shells) { const p = path.join(cache, d, `chrome-headless-shell-mac-${arch}`, 'chrome-headless-shell'); if (fs.existsSync(p)) return p; }
  const full = dirs.filter(d => /^chromium-\d+$/.test(d)).sort((x, y) => rev(y) - rev(x));
  for (const d of full) for (const app of ['Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing', 'Chromium.app/Contents/MacOS/Chromium']) {
    const p = path.join(cache, d, `chrome-mac-${arch}`, app); if (fs.existsSync(p)) return p;
  }
  return null;
}

const pw = loadPlaywright();
const executablePath = findChromium();
const qs = lang ? `?render&lang=${encodeURIComponent(lang)}` : '?render';
const url = pathToFileURL(path.resolve(html)).href + qs;
const browser = await pw.chromium.launch({ args: ['--allow-file-access-from-files', '--force-color-profile=srgb', '--hide-scrollbars'], ...(executablePath ? { executablePath } : {}) });

const probe = await browser.newPage();
await probe.goto(url);
await probe.waitForFunction(() => window.VIDEO && typeof window.seek === 'function');
const V = await probe.evaluate(() => window.VIDEO);
await probe.close();

async function openPage() {
  const page = await browser.newPage({ viewport: { width: V.w, height: V.h }, deviceScaleFactor: 1 });
  await page.goto(url);
  await page.waitForFunction(() => window.VIDEO && typeof window.seek === 'function');
  const bad = await page.evaluate(async () => {
    await Promise.all([...document.fonts].map(f => f.load().catch(() => {})));
    await document.fonts.ready;
    return [...document.fonts].filter(f => f.status !== 'loaded').map(f => f.family);
  });
  if (bad.length) console.warn('WARNING: fonts did not load:', [...new Set(bad)].join(', '));
  return page;
}
const shot = async (page, t) => { await page.evaluate(t => window.seek(t), t); return page.screenshot({ type: 'jpeg', quality: 95 }); };

if (a3 === '--stills') {
  const page = await openPage();
  const times = a4.split(',').map(Number), dir = out + '.frames';
  mkdirSync(dir, { recursive: true });
  for (let i = 0; i < times.length; i++) writeFileSync(`${dir}/${String(i).padStart(3, '0')}.jpg`, await shot(page, times[i]));
  await browser.close();
  const cols = Math.min(3, times.length), rows = Math.ceil(times.length / cols);
  await run(['-v', 'error', '-y', '-framerate', '1', '-i', `${dir}/%03d.jpg`, '-vf', `scale=${Math.min(960, V.w)}:-1,tile=${cols}x${rows}:padding=6:color=gray`, '-frames:v', '1', out]);
  rmSync(dir, { recursive: true });
  console.log('stills ->', out); process.exit(0);
}

const fps = +a3, sub = Math.max(1, +a4), workers = Math.max(1, +a5), N = Math.round(V.duration * fps);
const base = out.replace(/\.mp4$/, ''), silent = base + '_silent.mp4';
const vf = sub > 1 ? ['-vf', `tmix=frames=${sub},select='eq(mod(n\\,${sub})\\,${sub - 1})',setpts=N/(${fps}*TB)`] : [];
const t0 = Date.now(); let doneFrames = 0;
const per = Math.ceil(N / workers), segs = [];
await Promise.all(Array.from({ length: workers }, async (_, w) => {
  const a = w * per, b = Math.min(N, a + per); if (a >= b) return;
  const seg = `${base}_seg${w}.mp4`; segs[w] = seg;
  const page = await openPage();
  const ff = spawn('ffmpeg', ['-v', 'error', '-y', '-f', 'image2pipe', '-framerate', String(fps * sub), '-i', '-', ...vf,
    '-r', String(fps), '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '16', '-preset', 'medium', seg], { stdio: ['pipe', 'inherit', 'inherit'] });
  const closed = new Promise(r => ff.on('close', r));
  for (let f = a; f < b; f++) {
    for (let s = 0; s < sub; s++) {
      const buf = await shot(page, (f + (sub > 1 ? (s / sub) * 0.5 : 0)) / fps);
      if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
    }
    if (++doneFrames % 30 === 0) process.stdout.write(`\r${doneFrames}/${N} frames  ${((Date.now() - t0) / 1000).toFixed(0)}s`);
  }
  ff.stdin.end(); await closed; await page.close();
}));
const list = base + '_segs.txt';
writeFileSync(list, segs.filter(Boolean).map(s => `file '${path.resolve(s)}'`).join('\n'));
await run(['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', list, '-c', 'copy', '-movflags', '+faststart', '-map_metadata', '-1', silent]);
segs.filter(Boolean).forEach(s => rmSync(s)); rmSync(list);
console.log(`\nvideo -> ${silent}  (${((Date.now() - t0) / 1000).toFixed(0)}s)`);
await browser.close();
