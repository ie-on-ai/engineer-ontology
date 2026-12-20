// A stand-in for the chat application, to look at the desk in a browser:
//
//   node ea/desk/harness.mjs ROOT OUT.html [CASE] [--dark] [--bare] [--refuse-save] [--lose-save] [--stopped] [--ko]
//
// OUT.html holds the desk's page in a sandboxed frame, and a small host that answers it from what
// `ea desk --json` gives for the books at ROOT (without CASE: the list of cases). Saves are taken
// in memory alone and no file is written. The host shows what the agent was told under the page.
// --ko is an application in Korean. In full screen the host lies over the lowest 136 pixels, as one was
// seen to do. --bare passes no colours, --refuse-save answers every save as a person's no, --lose-save takes it
// and answers that the request timed out, and --stopped answers every call as when no agent runs.
// In the page's console `setup.slow` is how many milliseconds a save waits for its answer, and
// `setup.slowDesk` a desk that is read again. EA_BIN names the program, else cargo builds it.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const given = process.argv.slice(2);
const flags = given.filter((word) => word.startsWith('--'));
const [root, out, asked] = given.filter((word) => !word.startsWith('--'));
if (!root || !out) {
  console.error('usage: node ea/desk/harness.mjs ROOT OUT.html [CASE] [--dark] [--bare] [--refuse-save] [--lose-save] [--stopped] [--ko]');
  process.exit(2);
}
function desk(...args) {
  const [program, before] = process.env.EA_BIN ? [process.env.EA_BIN, []] : ['cargo', ['run', '--quiet', '--bin', 'ea', '--']];
  return JSON.parse(execFileSync(program, [...before, '--root', path.resolve(root), 'desk', ...args, '--json'], { cwd: path.resolve(HERE, '../..'), encoding: 'utf8', maxBuffer: 1 << 26 }));
}
const list = desk();
const cases = Object.fromEntries(list.cases.map((one) => [one.case, desk(one.case)]));
const opened = asked && desk(asked);
if (opened) cases[opened.case] = opened;

const COLOURS = {
  light: { '--color-background-primary': '#ffffff', '--color-background-secondary': '#f5f5f5', '--color-text-primary': '#262626', '--color-text-secondary': '#666666', '--color-border-primary': '#e5e5e5' },
  dark: { '--color-background-primary': '#161616', '--color-background-secondary': '#212121', '--color-text-primary': '#f5f5f5', '--color-text-secondary': '#a3a3a3', '--color-border-primary': '#2f2f2f' },
};
const theme = flags.includes('--dark') ? 'dark' : 'light';
const setup = {
  list, cases, opened: opened?.case ?? null, theme, variables: flags.includes('--bare') ? {} : COLOURS[theme],
  refuse: flags.includes('--refuse-save'), lose: flags.includes('--lose-save'), stopped: flags.includes('--stopped'), locale: flags.includes('--ko') ? 'ko-KR' : 'en-US', page: fs.readFileSync(path.join(HERE, 'desk.html'), 'utf8'),
};

/** The host, as it runs in the browser. */
function host(setup) {
  let given = null, lang = null;
  const frame = document.getElementById('frame'), log = document.getElementById('log');
  const held = {}, asNow = (data, id) => ({ ...data, can_save: true, read_at: new Date().toISOString().slice(0, 19) + 'Z', held: held[id ?? ''] ?? null, lang });
  const desk = (id) => asNow(id ? setup.cases[id] : setup.list, id);
  const result = (data) => ({ content: [{ type: 'text', text: 'text for the agent' }], isError: false, _meta: { 'ea/desk': data } });
  window.setup = setup; window.held = held; window.saves = []; window.told = [];
  const tools = {
    ea_desk: (args) => result(desk(args.case)),
    ea_hold: (args) => { lang = args.lang ?? lang; if (args.held) held[args.case ?? ''] = Object.keys(args.held).length ? args.held : null; return { content: [], isError: false }; },
    save_answers(args) {
      window.saves.push(args);
      if (setup.refuse) throw { code: -32000, message: 'Declined by the user.' };
      const data = setup.cases[args.case], at = new Date().toISOString().slice(0, 19) + 'Z';
      for (const answer of args.answers) {
        const point = [data.desk, data.desk_ko].flatMap((desk) => desk?.points ?? []).find((point) => point.say === answer.question);
        data.standing = data.standing.filter((decision) => decision.point !== point.id);
        if (!answer.withdraw) {
          const choice = point.choices.find((choice) => choice.title === answer.answer);
          data.standing.push({ at, point: point.id, choice: choice.id, say: point.say, title: choice.title, ...(answer.line !== undefined && { line: answer.line }), via: 'screen' });
        }
        data.seen += 1;
      }
      // Who has decided each point now, on the desk and in the list, as the server would say it.
      const stands = (point) => data.standing.find((decision) => decision.point === point.id), pickOf = (point) => point.choices.find((choice) => choice.pick);
      const ids = (pick) => data.desk.points.filter((point) => !stands(point) && !!pickOf(point) === pick).map((point) => point.id);
      data.asks = ids(false); data.agents = ids(true); data.open = [...data.asks, ...data.agents];
      const listed = setup.list.cases.find((one) => one.case === args.case);
      listed.seen = data.seen;
      listed.points.forEach((row, i) => {
        const words = (into, point) => {
          const decision = stands(point), pick = pickOf(point), choice = decision ? point.choices.find((choice) => choice.id === decision.choice) : pick;
          for (const key of ['title', 'why', 'picked']) delete into[key];
          if (choice) Object.assign(into, { title: choice.title, why: choice.why });
          if (decision && pick && pick.id !== decision.choice) into.picked = pick.title;
        };
        const point = data.desk.points[i], decision = stands(point), pick = pickOf(point);
        const line = decision ? decision.line : pick?.takes_line ? point.line.start : undefined;
        for (const key of ['at', 'line', 'line_shown']) delete row[key];
        Object.assign(row, { kind: decision ? 'yours' : pick ? 'agents' : 'asks', ...(decision && { at: decision.at }), ...(line !== undefined && { line, line_shown: `${+(line * 100).toFixed(1)}%` }) });
        words(row, point);
        if (row.ko) words(row.ko, data.desk_ko.points[i]);
      });
      held[args.case] = null;
      if (setup.lose) throw { code: -32001, message: 'Request timed out' };
      return result(desk(args.case));
    },
  };
  // A sandboxed frame has an opaque origin, so there is none to name; what is sent is the test's own.
  const post = (message) => frame.contentWindow.postMessage({ jsonrpc: '2.0', ...message }, '*'); // nosemgrep: wildcard-postmessage-configuration
  addEventListener('message', (event) => {
    if (event.source !== frame.contentWindow) return;
    const { id, method, params } = event.data;
    if (method === 'ui/notifications/initialized') post({ method: 'ui/notifications/tool-result', params: given ??= result({ ...desk(setup.opened), held: null }) });
    if (method === 'ui/notifications/size-changed' && frame.style.height !== '100vh') frame.style.height = `${params.height}px`;
    if (id === undefined) return;
    const reply = (answer) => setTimeout(() => post({ id, ...answer }), { save_answers: setup.slow, ea_desk: setup.slowDesk }[params?.name] ?? 0);
    try {
      let answer = {};
      if (method === 'ui/initialize') answer = { protocolVersion: '2026-01-26', hostInfo: { name: 'harness', version: '0' }, hostCapabilities: {}, hostContext: { theme: setup.theme, locale: setup.locale, styles: { variables: setup.variables }, displayMode: 'inline', availableDisplayModes: ['inline', 'fullscreen'] } };
      else if (method === 'ui/update-model-context') { window.told.push(params.content[0].text); log.textContent = params.content[0].text; }
      else if (method === 'ui/request-display-mode') {
        answer = { mode: params.mode };
        const full = params.mode === 'fullscreen';
        frame.style.height = full ? '100vh' : '320px';
        post({ method: 'ui/notifications/host-context-changed', params: { displayMode: params.mode, safeAreaInsets: { top: 0, right: 0, bottom: full ? 136 : 0, left: 0 } } });
      }
      else if (method === 'tools/call') {
        if (setup.stopped) throw { code: -32000, message: 'The app’s thread is not running. Send a message in the thread that created it to use the app again.' };
        answer = tools[params.name](params.arguments);
      }
      reply({ result: structuredClone(answer) });
    } catch (error) { reply({ error: { code: error.code ?? -32603, message: error.message ?? String(error) } }); }
  });
  // A host replays the result it was given when the page is loaded again; `askAgain` is a new call.
  window.reload = () => { frame.srcdoc = setup.page; };
  window.askAgain = () => { given = null; window.reload(); };
  window.reload();
}

const inScript = (value) => JSON.stringify(value).replaceAll('<', '\\u003c');
fs.writeFileSync(out, `<!DOCTYPE html><meta charset="utf-8"><title>The desk, in a stand-in host</title>
<style>body{margin:0 auto;max-width:1000px;background:${setup.variables['--color-background-primary'] ?? '#888'}}iframe{display:block;width:100%;border:0;height:320px}pre{font:12px/1.5 ui-monospace,monospace;white-space:pre-wrap;padding:12px;color:#888}</style>
<iframe id="frame" title="desk" sandbox="allow-scripts"></iframe><pre id="log"></pre>
<script>(${host})(${inScript(setup)})</script>\n`);
console.log(`wrote ${out}`);
