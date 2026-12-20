// The logic of the desk's page, without a browser: `node --test ea/desk/test.mjs`. It runs the
// page's own <script id="logic"> on what `ea desk --json` gives for the made-up case.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import vm from 'node:vm';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const PAGE = fs.readFileSync(path.join(HERE, 'desk.html'), 'utf8');
const CASE = '2026-01-05-pump-seal';
const FILE = `cases/${CASE}/decisions.json`;

const context = vm.createContext({});
vm.runInContext(PAGE.match(/<script id="logic">([\s\S]*?)<\/script>/)[1], context);
/** A result as a plain value of this realm, so that it can be compared. */
const plain = (value) => (value === undefined ? undefined : JSON.parse(JSON.stringify(value)));
const desk = new Proxy({}, { get: (_, name) => (...given) => plain(context.desk[name](...given)) });

const read = (korean) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ea-desk-test-'));
  fs.cpSync(path.join(ROOT, 'ea/tests/fixtures/books'), dir, { recursive: true });
  fs.cpSync(path.join(ROOT, 'ea/tests/fixtures/desk'), path.join(dir, 'cases', CASE), { recursive: true });
  if (korean) fs.copyFileSync(path.join(ROOT, 'ea/tests/fixtures/desk-ko.json'), path.join(dir, 'cases', CASE, 'desk.json'));
  const args = ['--root', dir, 'desk', CASE, '--json'];
  const text = process.env.EA_BIN
    ? execFileSync(process.env.EA_BIN, args, { encoding: 'utf8' })
    : execFileSync('cargo', ['run', '--quiet', '--bin', 'ea', '--', ...args], { cwd: ROOT, encoding: 'utf8' });
  fs.rmSync(dir, { recursive: true });
  return JSON.parse(text);
};
const data = read(false), both = read(true);
const [days, line] = data.desk.points;
const [ask, count, keep] = days.choices;
const standing = (point, choice, at = '2026-12-17T09:30:00Z', more = {}) => ({
  at, point: point.id, choice: choice.id, say: point.say, title: choice.title, via: 'screen', ...more,
});
/** A choice as the page holds it: with the words and the line the person saw. */
const chosen = (point, choice, more = {}) => ({ choice: choice.id, say: point.say, title: choice.title, ...more });
const test40 = line.choices[0];

test('counts how many of each group lie on or above the line', () => {
  assert.deepEqual(desk.countAbove(data.rows, 0.4), {
    leak: { above: 3, of: 4 }, similar: { above: 6, of: 6 }, other: { above: 0, of: 30 },
  });
  assert.deepEqual(desk.countAbove(data.rows, 0.33).leak, { above: 4, of: 4 });
  assert.deepEqual(desk.countAbove([['d', 0.5, 'a']], 0.5), { a: { above: 1, of: 1 } });
});

test('a dragged line is a tidy number within its range', () => {
  assert.equal(desk.tidyLine(0.33000000000000002, line.line, 'share'), 0.33);
  assert.equal(desk.tidyLine(0.334999, line.line, 'share'), 0.33);
  assert.equal(desk.tidyLine(1.7, line.line, 'share'), 1);
  assert.equal(desk.tidyLine(-1, line.line, 'share'), 0.1);
  assert.equal(desk.tidyLine(31.26, { min: 30, max: 80 }, 'number'), 31.5);
  assert.equal(desk.tidyLine(0.00123456, { min: 0.001, max: 0.002 }, 'number'), 0.00123);
});

test('a choice draws one group as another', () => {
  assert.equal(desk.drawnAs('similar', count), 'leak');
  assert.equal(desk.drawnAs('other', count), 'other');
  assert.equal(desk.drawnAs('similar', ask), 'similar');
  assert.equal(desk.drawnAs('similar', undefined), 'similar');
});

test('a point is decided by the person, by the agent, or by nobody yet', () => {
  assert.deepEqual(data.desk.points.map((point) => desk.kindOf(data, point.id)), ['agents', 'agents']);
  const decided = { ...data, standing: [standing(days, keep)] };
  assert.deepEqual(decided.desk.points.map((point) => desk.kindOf(decided, point.id)), ['yours', 'agents']);
  const asking = { ...data, agents: ['fixed-line'], asks: ['similar-days'] };
  assert.equal(desk.kindOf(asking, 'similar-days'), 'asks');
  assert.deepEqual([desk.pickInWords(data, days), desk.pickInWords(data, line)], ['Ask the operator first', 'Test this line on new data, line 40%']);
});

test('the list has every point under who decided it, and keeping one saves the pick as it reads', () => {
  const point = (id, kind, more) => ({ id, kind, say: `Q ${id}`, ...more });
  const list = { cases: [
    { case: 'b', title: 'B', title_ko: '나', seen: 2, points: [point('p1', 'yours', { title: 'T1', picked: 'T0', at: '2026-12-17T09:30:00Z', ko: { say: '질문 1', title: '답 1', picked: '답 0' } }), point('p2', 'agents', { title: 'T2', why: 'W2', line: 0.4, line_shown: '40%', ko: { say: '질문 2', title: '답 2', why: '까닭 2' } })] },
    { case: 'a', title: 'A', title_ko: null, seen: 0, points: [point('p3', 'asks', { needs: 'N3' }), point('p4', 'agents', { title: 'T4', why: 'W4' })] },
  ] };
  const groups = desk.grouped(desk.inLanguage(list, 'en'));
  assert.deepEqual(Object.fromEntries(Object.entries(groups).map(([kind, rows]) => [kind, rows.map((row) => `${row.case}/${row.id}`)])), { asks: ['a/p3'], agents: ['b/p2', 'a/p4'], yours: ['b/p1'] });
  assert.deepEqual([groups.agents[0].of, groups.agents[0].seen], ['B', 2]);
  assert.deepEqual(desk.toKeep(groups.agents[0]), { case: 'b', answers: [{ question: 'Q p2', answer: 'T2', line: 0.4 }], seen: 2 });
  assert.deepEqual(desk.toKeep(groups.agents[1]), { case: 'a', answers: [{ question: 'Q p4', answer: 'T4' }], seen: 0 });
  const korean = desk.grouped(desk.inLanguage(list, 'ko'));
  assert.deepEqual([korean.agents[0].of, korean.agents[0].say, korean.agents[0].title, korean.agents[0].why, korean.yours[0].picked], ['나', '질문 2', '답 2', '까닭 2', '답 0']);
  assert.deepEqual([korean.asks[0].of, korean.asks[0].say], ['A', 'Q p3'], 'a desk with no Korean stays in English');
  assert.deepEqual(desk.toKeep(korean.agents[0]).answers, [{ question: '질문 2', answer: '답 2', line: 0.4 }]);
});

test('the next question is the first one open and not chosen yet', () => {
  assert.equal(desk.nextOpen(data, { answers: {} }), 'similar-days');
  assert.equal(desk.nextOpen(data, { answers: { 'similar-days': { choice: 'ask' } } }), 'fixed-line');
  const both = { 'similar-days': { choice: 'ask' }, 'fixed-line': { choice: 'drop' } };
  assert.equal(desk.nextOpen(data, { answers: both }), null);
  assert.equal(desk.nextOpen({ ...data, open: ['fixed-line'] }, { answers: {} }), 'fixed-line');
});

test('what is saved reads as the person saw it', () => {
  const held = { answers: { 'similar-days': chosen(days, ask), 'fixed-line': chosen(line, test40, { line: 0.4 }) }, lines: {} };
  assert.deepEqual(desk.toSave(data, held), {
    case: CASE, seen: 0,
    answers: [{ question: days.say, answer: ask.title }, { question: line.say, answer: line.choices[0].title, line: 0.4 }],
  });
  const moved = { answers: { 'fixed-line': chosen(line, test40, { line: 0.33 }) }, lines: { 'fixed-line': 0.33 } };
  assert.deepEqual(desk.toSave(data, moved).answers[0].line, 0.33);
  const dropped = { answers: { 'fixed-line': chosen(line, line.choices[1]) }, lines: { 'fixed-line': 0.33 } };
  assert.deepEqual(desk.toSave(data, dropped).answers, [{ question: line.say, answer: 'Drop the idea' }]);
  const back = { answers: { 'similar-days': { withdraw: true } } };
  assert.deepEqual(desk.toSave(data, back).answers, [{ question: days.say, withdraw: true }]);
});

test('a decided line stays where it was decided, and moving it is a new answer', () => {
  const test = line.choices[0], decided = { ...data, seen: 1, open: ['similar-days'], standing: [standing(line, test, undefined, { line: 0.44 })] };
  const none = { answers: {}, lines: {} };
  assert.equal(desk.lineOf(data, line, none), 0.4);
  assert.equal(desk.lineOf(decided, line, none), 0.44);
  assert.equal(desk.lineOf(decided, line, { answers: {}, lines: { 'fixed-line': 0.5 } }), 0.5);
  const key = context.desk.keyOf(decided.standing[0]);
  assert.deepEqual(desk.answerFor(decided, line, { answers: {}, lines: { 'fixed-line': 0.5 } }, 'test'), chosen(line, test, { line: 0.5, over: key }));
  assert.equal(desk.answerFor(decided, line, none, 'test'), null, 'the same again is no new answer');
  assert.deepEqual(desk.answerFor(decided, line, none, 'drop'), chosen(line, line.choices[1], { over: key }));
  assert.deepEqual(desk.answerFor(decided, line, none, ''), { withdraw: true, over: key });
  assert.deepEqual(desk.answerFor(data, line, none, 'test'), chosen(line, test, { line: 0.4, over: null }), 'a line left where it was is an answer too');
  assert.equal(desk.lineOf(data, line, { answers: { 'fixed-line': chosen(line, test, { line: 0.37 }) }, lines: {} }), 0.37);
});

test('an answer to a question, a choice or a line that has changed since is not kept', () => {
  const held = { answers: { 'similar-days': chosen(days, ask), 'fixed-line': chosen(line, test40, { line: 0.4 }) }, lines: {}, at: 'fixed-line' };
  const now = (change) => { const other = structuredClone(data); change(...other.desk.points); return desk.catchUp(other, held); };
  assert.deepEqual(now(() => {}).reworded, []);
  for (const [change, left, said] of [
    [(one) => { one.say = 'Should they be thrown out?'; }, ['fixed-line'], days.say],
    [(one) => { one.choices[0].title = 'Throw them out'; }, ['fixed-line'], days.say],
    [(one) => { one.choices.shift(); }, ['fixed-line'], days.say],
    [(one) => { one.id = 'other-days'; }, ['fixed-line'], days.say],
    [(_, two) => { Object.assign(two.line, { min: 0.6, max: 0.9, start: 0.7 }); }, ['similar-days'], line.say],
    [(_, two) => { two.choices[0].takes_line = false; }, ['similar-days'], line.say],
  ]) {
    const met = now(change);
    assert.deepEqual(Object.keys(met.held.answers), left);
    assert.deepEqual(met.reworded, [said]);
  }
  const moved = now((_, two) => { two.line.start = 0.7; });
  assert.deepEqual([moved.reworded, moved.held.answers['fixed-line'].line], [[], 0.4], 'the line stays where the person saw it');
});

test('a save whose answer was lost is looked up, not guessed', () => {
  const sent = { answers: { 'similar-days': chosen(days, ask), 'fixed-line': chosen(line, test40, { line: 0.4 }) } };
  const two = [standing(days, ask), standing(line, test40, undefined, { line: 0.4 })];
  assert.equal(desk.landed({ ...data, seen: 2, standing: two }, sent), true);
  assert.equal(desk.landed(data, sent), false);
  assert.equal(desk.landed({ ...data, seen: 1, standing: [two[0]] }, sent), false);
  assert.equal(desk.landed({ ...data, seen: 2, standing: [two[0], standing(line, test40, undefined, { line: 0.5 })] }, sent), false);
  const back = { answers: { 'similar-days': { withdraw: true, over: 'x' } } };
  assert.equal(desk.landed({ ...data, seen: 2 }, back), true);
  assert.equal(desk.landed({ ...data, seen: 1, standing: [two[0]] }, back), false);
});

test('a list opens the case that was open on it, and a newer list does not', () => {
  const held = { case: CASE, at: '2026-12-17T09:30:00.500Z' };
  assert.equal(desk.reopens(held, '2026-12-17T09:00:00Z'), CASE);
  assert.equal(desk.reopens(held, '2026-12-17T09:30:05Z'), null);
  assert.equal(desk.reopens(null, '2026-12-17T09:00:00Z'), null);
  assert.equal(desk.reopens({}, '2026-12-17T09:00:00Z'), null);
});

test('a decision made meanwhile is met before it is replaced', () => {
  const held = { answers: { 'similar-days': chosen(days, count, { over: null }), 'fixed-line': chosen(line, line.choices[1], { over: null }) }, lines: {} };
  const newer = { ...data, seen: 1, open: ['fixed-line'], standing: [standing(days, ask)] };
  const met = desk.catchUp(newer, held);
  assert.deepEqual(met.changed, ['similar-days']);
  assert.equal(met.held.answers['similar-days'].choice, 'count');
  assert.deepEqual(desk.catchUp(newer, met.held).changed, [], 'it is said once');
  assert.deepEqual(desk.catchUp(data, held).changed, []);

  const same = { ...data, seen: 1, open: ['fixed-line'], standing: [standing(days, count)] };
  assert.deepEqual(Object.keys(desk.catchUp(same, held).held.answers), ['fixed-line'], 'what is decided already is not held');
  const back = { answers: { 'similar-days': { withdraw: true, over: 'x' } } };
  assert.deepEqual(desk.catchUp(data, back).held.answers, {}, 'nothing is left to take back');
});

test('a choice made before the kept ones are known takes none of them away', () => {
  const kept = { answers: { 'similar-days': chosen(days, ask) }, lines: { 'fixed-line': 0.5 }, at: 'similar-days', saved: true };
  assert.deepEqual(desk.joined(kept, { answers: {}, lines: {}, at: 'fixed-line', day: 3 }), { ...kept, at: 'fixed-line', day: 3 });
  assert.equal(desk.joined(kept, { answers: { 'similar-days': chosen(days, count) }, lines: {} }).answers['similar-days'].choice, 'count');
  assert.deepEqual(desk.joined(null, { answers: {}, lines: {} }), { answers: {}, lines: {} });
});

test('what is held fits the desk as it now is', () => {
  const odd = {
    answers: { 'similar-days': { choice: 'gone' }, nowhere: { choice: 'ask' }, 'fixed-line': chosen(line, test40, { line: 1 }) },
    lines: { 'fixed-line': 7, nowhere: 1 }, at: 'nowhere', day: 4000,
  };
  const { held } = desk.catchUp(data, odd);
  assert.deepEqual(Object.keys(held.answers), ['fixed-line']);
  assert.deepEqual(held.lines, { 'fixed-line': 1 });
  assert.equal(held.at, undefined);
  assert.equal(held.day, undefined);
  assert.deepEqual(desk.catchUp(data, null).held, { answers: {}, lines: {} });
});

test('the agent is told what the person looks at', () => {
  const held = { at: 'fixed-line', day: 14, answers: { 'similar-days': { choice: 'ask' } }, lines: { 'fixed-line': 0.33 } };
  const text = context.desk.context(data, held);
  for (const part of [CASE, 'fixed-line', line.say, '15 February 2026: Time under load 97%', 'Reported leak', "Operator's note: seal changed, floor wet", '33%', ask.title, 'not saved']) {
    assert.ok(text.includes(part), `${part} is not in: ${text}`);
  }
  assert.ok(text.includes('The agent decided it: Test this line on new data, line 40%. It stands unless the person overrules it.'), text);
  assert.ok(context.desk.context({ ...data, standing: [standing(line, test40, undefined, { line: 0.5 })] }, held).includes('The person has decided it.'));
  assert.ok(context.desk.context({ ...data, agents: [], asks: ['fixed-line'] }, held).includes('Only the person can answer it.'));
  assert.ok(!text.includes('commit'));
  const saved = context.desk.context({ ...data, standing: [standing(days, ask)] }, { answers: {}, lines: {}, saved: true });
  assert.ok(saved.includes(FILE) && saved.includes('that file alone'), saved);
  assert.ok(!saved.includes('not saved'), saved);
  const whole = context.desk.context({ ...data, path: `/books/${FILE}` }, { answers: {}, lines: {}, saved: true });
  assert.ok(whole.includes(`If /books/${FILE} has`), `the agent may work in another folder: ${whole}`);
  assert.ok(saved.includes('ea_desk') && !saved.includes(ask.title), `what stands may change in the conversation, so it is not told here: ${saved}`);
  assert.ok(!desk.context(data, held).includes('seal changed, floor wet; '), 'no other row');
});

test('the agent is told how many lie on or above the line, for it may have no way to count', () => {
  const text = context.desk.context(data, { at: 'fixed-line', answers: {}, lines: { 'fixed-line': 0.64 } });
  assert.ok(text.includes('On or above 64%: Reported leak 2 of 4; Looks similar, no report 4 of 6; Other day 0 of 30.'), text);
});

// ---- in Korean ----

const korean = desk.inLanguage(both, 'ko'), [daysKo, lineKo] = korean.desk.points;

test('a desk is shown in the language asked for, when it has it', () => {
  assert.deepEqual([korean.lang, korean.desk], ['ko', both.desk_ko]);
  assert.deepEqual([desk.inLanguage(both, 'en').lang, desk.inLanguage(both, 'en').desk], ['en', both.desk]);
  assert.deepEqual([desk.inLanguage(data, 'ko').lang, desk.inLanguage(data, 'ko').desk], ['en', data.desk], 'one page is in one language');
  const list = (title_ko) => ({ cases: [{ case: CASE, title: 'A', title_ko, points: [] }, { case: 'b', title: 'B', title_ko: null, points: [] }] });
  assert.deepEqual(desk.inLanguage(list('가'), 'ko').cases.map((one) => one.title), ['가', 'B']);
  assert.deepEqual([desk.inLanguage(list('가'), 'ko').lang, desk.inLanguage(list(null), 'ko').lang, desk.inLanguage({ cases: [] }, 'ko').lang], ['ko', 'en', 'ko']);
  assert.deepEqual([desk.inLanguage(list('가'), 'ko').both, desk.inLanguage(list(null), 'ko').both, korean.both, desk.inLanguage(data, 'ko').both], [true, false, true, false]);
});

test('the language is the one chosen, else the one of the application', () => {
  assert.deepEqual(['ko', 'ko-KR', 'KO_kr', 'en-US', 'kok', 'ja', '', undefined].map((locale) => desk.languageOf(locale)), ['ko', 'ko', 'ko', 'en', 'en', 'en', 'en', 'en']);
});

test('every fixed word is there in both languages', () => {
  const { en, ko } = context.desk.WORDS;
  assert.deepEqual(Object.keys(ko).sort(), Object.keys(en).sort());
  for (const key in en) {
    assert.equal(typeof ko[key], typeof en[key], key);
    if (typeof en[key] === 'function') assert.equal(ko[key].length, en[key].length, key);
    else if (typeof en[key] === 'object') {
      assert.deepEqual(Object.keys(ko[key]), Object.keys(en[key]), key);
      for (const part in en[key]) assert.ok(/[가-힣]/.test(ko[key][part]) && !/[가-힣]/.test(en[key][part]), `${key}.${part}`);
    } else assert.ok(/[가-힣]/.test(ko[key]) && !/[가-힣]/.test(en[key]), key);
  }
});

test('an answer keeps the language it was chosen in', () => {
  const answer = desk.answerFor(korean, lineKo, { answers: {}, lines: {} }, 'test');
  assert.deepEqual([answer.say, answer.title], [lineKo.say, lineKo.choices[0].title]);
  const held = { answers: { 'fixed-line': answer, 'similar-days': chosen(days, ask) }, lines: {} };
  for (const lang of ['ko', 'en']) {
    const now = desk.inLanguage(both, lang), met = desk.catchUp(now, held);
    assert.deepEqual([Object.keys(met.held.answers).length, met.reworded], [2, []], lang);
    assert.deepEqual(desk.toSave(now, held).answers, [{ question: days.say, answer: ask.title }, { question: lineKo.say, answer: lineKo.choices[0].title, line: 0.4 }]);
  }
  const mixed = { answers: { 'similar-days': { choice: 'ask', say: daysKo.say, title: ask.title } }, lines: {} };
  assert.deepEqual(desk.catchUp(korean, mixed).reworded, [daysKo.say], 'words that never stood together');
});

test('a decision is told in the language of the page, while its words are still those of the desk', () => {
  const told = (now, decision) => desk.decidedInWords(now, decision);
  const inEnglish = standing(days, ask), inKorean = standing(daysKo, daysKo.choices[0]);
  assert.equal(told(korean, inEnglish), '작업자에게 먼저 묻는다 (2026년 12월 17일)');
  assert.equal(told(desk.inLanguage(both, 'en'), inKorean), 'Ask the operator first, on 17 December 2026');
  assert.equal(told(korean, { ...inEnglish, title: 'Ask them' }), 'Ask them (2026년 12월 17일)', 'words the desk no longer has stay as they were');
});

test('numbers and days read as a person writes them in Korean', () => {
  assert.equal(desk.shown('2026-02-03', 'date', 'ko'), '2026년 2월 3일');
  assert.equal(desk.shown(0.075, 'share', 'ko'), '7.5%');
  assert.equal(desk.perDay('2026-02-03', false, 'ko'), '2월 3일');
  assert.deepEqual(['2026-01-01', '2026-03-01'].map((day) => desk.perDay(day, true, 'ko')), ['2026년 1월', '3월']);
  assert.equal(desk.momentOf(new Date(2026, 11, 17, 9, 5).toISOString(), true, 'ko'), '2026년 12월 17일 09:05');
  assert.equal(desk.countInWords(korean, 0.64), '64% 이상: 누수 신고 4개 중 2개, 비슷하지만 신고 없음 6개 중 4개, 그 밖의 날 30개 중 0개');
  assert.ok(desk.widthOf('2월 3일') > desk.widthOf('3 Feb.'));
});

test('the agent is told in English, and how the question reads in Korean', () => {
  const held = { at: 'fixed-line', day: 14, answers: {}, lines: {} };
  const text = context.desk.context(context.desk.inLanguage(both, 'ko'), held);
  for (const part of [line.say, lineKo.say, 'Korean', '15 February 2026: Time under load 97%', 'On or above 40%']) assert.ok(text.includes(part), `${part} is not in: ${text}`);
  assert.ok(!context.desk.context(context.desk.inLanguage(both, 'en'), held).includes('Korean'));
});

test('a sentence that ends in a quotation gets no second full stop', () => {
  assert.equal(desk.ended('Drop the idea'), 'Drop the idea.');
  assert.equal(desk.ended('“Drop it.”'), '“Drop it.”');
  assert.equal(desk.ended('“Drop it”'), '“Drop it”.');
  assert.equal(desk.ended('Really?'), 'Really?');
});

test('numbers and days read as a person writes them', () => {
  assert.equal(desk.shown(0.4, 'share'), '40%');
  assert.equal(desk.shown(0.075, 'share'), '7.5%');
  assert.equal(desk.shown(1234.5678, 'number'), '1,234.57');
  assert.equal(desk.shown(0.00123456, 'number'), '0.001235');
  assert.equal(desk.shown('2026-02-03', 'date'), '3 February 2026');
});

test('the day of a decision is the day where the person is', () => {
  const at = new Date(2026, 11, 17, 0, 30);
  assert.equal(desk.momentOf(at.toISOString().slice(0, 19) + 'Z'), '17 December 2026');
  assert.equal(desk.momentOf(at.toISOString().slice(0, 19) + 'Z', true), '17 December 2026, 00:30');
});

test('an axis has a few round marks that cover the dots', () => {
  assert.deepEqual(desk.ticks(0, 1), [0, 0.2, 0.4, 0.6, 0.8, 1]);
  const cover = desk.ticks(31, 78);
  assert.ok(cover[0] <= 31 && cover.at(-1) >= 78 && cover.length <= 7, cover);
  assert.ok(desk.ticks(5, 5).length >= 2, 'one value alone');
  assert.ok(desk.ticks(-0.002, 0.0031).length <= 7);
  const months = desk.dayTicks('2026-02-01', '2026-08-31');
  assert.ok(months.length >= 3 && months.length <= 8 && months.every((day) => day.endsWith('-01')), months);
  const short = desk.dayTicks('2026-02-01', '2026-03-12');
  assert.ok(short.length >= 3 && short.length <= 8, short);
  assert.deepEqual(desk.dayTicks('2026-02-01', '2026-02-01'), ['2026-02-01']);
  assert.ok(desk.dayTicks('1990-02-01', '2026-02-01').length <= 8);
});

test('only one part of the page knows its host, and nothing leaves it', () => {
  const host = PAGE.match(/\/\/ <host>[\s\S]*?\/\/ <\/host>/)[0];
  assert.ok(host.includes('ui/initialize'));
  assert.ok(!PAGE.replace(host, '').includes('ui/'));
  for (const banned of ['http:', 'https:', 'innerHTML', 'outerHTML', 'insertAdjacentHTML', 'T3', 'eval(', 'src=']) {
    assert.ok(!PAGE.includes(banned), banned);
  }
});
