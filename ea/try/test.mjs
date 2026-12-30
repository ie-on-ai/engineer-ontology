// The First checks page's rules, held to the tool: what the page allows, lists and orders is what
// `ea methods --for` and `ea like` allow, list and order.
//
//   node --test ea/try/test.mjs
//
// The books are the made-up ones of ea/tests/fixtures/books, exported into a temporary folder.
// EA_BIN names the program (else `cargo run`). EA_TRY_ROOT names another workbench to hold the
// rules to as well, EA_TRY_LABELS its Korean label file, which must then leave no id out, and
// EA_TRY_SETUP its setup file, whose example and address must then be ones the page will use.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

import model from './model.js';
import words from './words.js';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const EA_DIR = path.resolve(HERE, '..');
const WORKSPACE_ROOT = path.resolve(EA_DIR, '..');
const FIXTURE_BOOKS = path.join(EA_DIR, 'tests', 'fixtures', 'books');
const PUMP = '2026-01-05-pump-seal';
const PRESS = '2026-01-12-press-drift';

/** Runs `ea` on a workbench and returns what it prints. */
function ea(root, args) {
  const options = { cwd: WORKSPACE_ROOT, encoding: 'utf8', maxBuffer: 1 << 26 };
  if (process.env.EA_BIN) return execFileSync(process.env.EA_BIN, ['--root', root, ...args], options);
  return execFileSync('cargo', ['run', '--quiet', '--bin', 'ea', '--', '--root', root, ...args], options);
}

function editJson(file, change) {
  const value = JSON.parse(fs.readFileSync(file, 'utf8'));
  change(value);
  fs.writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
}

const scratch = [];
test.after(() => {
  for (const dir of scratch) fs.rmSync(dir, { recursive: true, force: true });
});

/** A copy of a workbench in a temporary folder, changed by `prepare`, exported, and read. */
function bench(from, prepare, exportArgs = ['--first-checks']) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ea-try-test-'));
  scratch.push(dir);
  fs.cpSync(from, dir, { recursive: true });
  fs.rmSync(path.join(dir, 'export'), { recursive: true, force: true });
  if (prepare) prepare(dir);
  ea(dir, ['export', ...exportArgs]);
  const files = {};
  for (const [name, file] of Object.entries(model.FILES)) {
    const at = path.join(dir, 'export', file);
    if (fs.existsSync(at)) files[name] = JSON.parse(fs.readFileSync(at, 'utf8'));
  }
  return { dir, files, catalog: model.readCatalog(files) };
}

/** The made-up books with every record published, and lessons on both cases. */
const full = bench(FIXTURE_BOOKS, (dir) => {
  for (const name of ['press-a', 'press-b']) {
    editJson(path.join(dir, 'datasets', `${name}.json`), (record) => {
      record.publish = { decision: 'yes', date: '2026-01-13' };
    });
  }
  editJson(path.join(dir, 'cases', PRESS, 'tags.json'), (tags) => {
    tags.review = ['The slow strokes were counted before the limit was written down.'];
    tags.rules_added = ['name-the-unit'];
    tags.rules_extended = ['count-first'];
  });
});
/**
 * The made-up books and six more cases, each a copy of the pump case with a machine kind, failures
 * and a record of its own: enough cases for a band to take another's, and for the five nearest by
 * data to be fewer than all that share a tick.
 */
const MORE = [
  ['2026-02-01-compressor-leak', 'compressor', ['leak'], ['one-unit', 'normal-period', 'slow']],
  ['2026-02-02-compressor-drift', 'compressor', ['drift'], ['several-units', 'set-states']],
  ['2026-02-03-pump-drift', 'pump', ['drift', 'leak'], ['several-units', 'slow']],
  ['2026-02-04-press-leak', 'press', ['leak'], ['several-units', 'normal-period']],
  ['2026-02-05-pump-seal-again', 'pump', ['leak'], ['one-unit', 'slow']],
  ['2026-02-06-press-drift-again', 'press', ['drift'], ['one-unit', 'set-states', 'slow']],
  // A closed case whose tags were never written: the tool lists it nowhere, and nor may the page.
  ['2026-02-07-pump-untagged', null, [], ['one-unit', 'normal-period', 'slow']],
];
const wide = bench(FIXTURE_BOOKS, (dir) => {
  for (const name of ['press-a', 'press-b']) {
    editJson(path.join(dir, 'datasets', `${name}.json`), (record) => {
      record.publish = { decision: 'yes', date: '2026-01-13' };
    });
  }
  // A method with two needs: one tick of each must be there.
  editJson(path.join(dir, 'lists', 'methods.json'), (methods) => {
    methods.push({ id: 'paired-drift', title: 'drift across machines', when: 'several machines, and the level moves slowly', questions: [3], needs: ['several-units', 'slow'] });
  });
  // Two signal dictionaries: `ea like --record` then prints a band of like signals after the band
  // of like data, which is not the page's and must not be read as part of it.
  const kinds = ['pressure', 'current'];
  fs.writeFileSync(path.join(dir, 'lists', 'signals.json'), `${JSON.stringify(kinds.map((id) => ({ id, title: id, means: 'made up' })), null, 2)}\n`);
  editJson(path.join(dir, 'ontology.json'), (declared) => {
    declared.lists.push({ name: 'signals', file: 'lists/signals.json', ids: '[].id' });
    declared.uses.push({ files: 'datasets/*.signals.json', field: 'signals[].kind', list: 'signals' });
  });
  const signal = (column, kind) => ({ column, means: 'made up meaning', kind, unit: 'none', rate: '1 Hz', source: 'made up guide' });
  for (const name of ['pump-a', 'press-a']) {
    const dictionary = { status: 'draft', signals: [signal('p_out', 'pressure'), signal('i_m', 'current')] };
    fs.writeFileSync(path.join(dir, 'datasets', `${name}.signals.json`), `${JSON.stringify(dictionary, null, 2)}\n`);
  }
  MORE.forEach(([id, machine, fails, shape], n) => {
    const record = `more-${n + 1}`;
    fs.cpSync(path.join(dir, 'cases', PUMP), path.join(dir, 'cases', id), { recursive: true });
    editJson(path.join(dir, 'cases', id, 'case.json'), (found) => {
      found.id = id;
      found.dataset = record;
    });
    if (machine) {
      editJson(path.join(dir, 'cases', id, 'tags.json'), (tags) => {
        tags.short = `More ${n + 1}`;
        tags.machine = machine;
        tags.goes_wrong = fails;
      });
    } else {
      fs.rmSync(path.join(dir, 'cases', id, 'tags.json'));
    }
    const publish = { decision: 'yes', date: '2026-02-01', note: 'made up' };
    fs.writeFileSync(path.join(dir, 'datasets', `${record}.json`), `${JSON.stringify({ name: record, access: 'open', licence: 'CC-BY-4.0', publish, shape }, null, 2)}\n`);
  });
});
/** The made-up books as they are: the press case is left out. */
const partial = bench(FIXTURE_BOOKS);
/** The made-up books exported without `--first-checks`. */
const plain = bench(FIXTURE_BOOKS, null, []);
/** Another workbench, when one is named. */
const other = process.env.EA_TRY_ROOT ? bench(path.resolve(process.env.EA_TRY_ROOT)) : null;
/** The workbenches whose answers are held to the tool. */
const held = other ? [full, wide, other] : [full, wide];

const ids = (list) => list.map((item) => item.id);

/** The bands of a look-up's text: each head with the ids of the cases listed under it. */
function bandsOf(out) {
  const bands = [];
  for (const line of out.split('\n')) {
    if (/^(Same |Like )/.test(line)) {
      // `Like signals` is a band of the tool's own, which the page does not have.
      const heads = [['Same machine kind', 'machine'], ['Same group', 'group'], ['Same failure', 'fails'], ['Like data', 'data']];
      const by = (heads.find(([head]) => line.startsWith(head)) || ['', 'other'])[1];
      bands.push({ by, ids: [] });
    } else if (bands.length) {
      const last = bands[bands.length - 1];
      const row = last.by === 'data' ? /^\s+\d+ shared\s+(\S+)/.exec(line) : /^(\S+)/.exec(line);
      if (row) last.ids.push(row[1]);
    }
  }
  return bands;
}

/** Whether the catalog holds every closed case of the books, so that a count of cases agrees. */
function nothingLeftOut(b) {
  return JSON.parse(ea(b.dir, ['cases', '--json'])).length === b.catalog.cases.length;
}

test('methods_agree_with_the_tool', () => {
  for (const b of held) {
    let asked = 0;
    for (const record of b.catalog.records) {
      if (!(record.shape || []).length) continue;
      const tool = JSON.parse(ea(b.dir, ['methods', '--for', record.name, '--json']));
      assert.deepEqual(ids(model.allowed(b.catalog, record.shape)), ids(tool), record.name);
      asked += 1;
    }
    assert.ok(asked > 0, 'no record with ticks was asked');
  }
});

test('a_need_may_be_one_tick_or_several', () => {
  assert.equal(model.fits({ needs: ['slow'] }, ['slow']), true);
  assert.equal(model.fits({ needs: ['slow'] }, ['one-unit']), false);
  assert.equal(model.fits({ needs: [['normal-period', 'set-states']] }, ['set-states']), true);
  assert.equal(model.fits({ needs: [['normal-period', 'set-states'], 'slow'] }, ['set-states']), false);
  assert.equal(model.fits({ needs: [] }, ['one-unit']), true);
  assert.equal(model.fits({}, ['one-unit']), true);
  const methods = [
    { id: 'any', title: 'any', needs: [] },
    { id: 'bare', title: 'bare', needs: ['slow'] },
    { id: 'two-short', title: 'two short', needs: ['slow', 'several-units'] },
  ];
  const catalog = { ...full.catalog, methods };
  assert.deepEqual(ids(model.allowed(catalog, ['one-unit'])), ['any']);
  assert.deepEqual(model.oneShort(catalog, ['one-unit']).map((short) => [short.method.id, short.ticks]), [['bare', ['slow']]]);
});

test('one_short_names_the_missing_need', () => {
  const record = full.catalog.records.find((found) => found.name === 'pump-a');
  assert.deepEqual(ids(model.allowed(full.catalog, record.shape)), ['own-baseline']);
  const less = record.shape.filter((tick) => tick !== 'normal-period');
  assert.deepEqual(ids(model.allowed(full.catalog, less)), []);
  const short = model.oneShort(full.catalog, less).map((entry) => [entry.method.id, entry.ticks]);
  assert.deepEqual(short, [
    ['own-baseline', ['normal-period', 'set-states']],
    ['change-points', ['slow']],
    ['peer-compare', ['several-units']],
  ]);
  // By what the data would gain: each tick with the methods it would open, in the list's order.
  assert.deepEqual(
    model.byTick(full.catalog, model.oneShort(full.catalog, less)).map((gain) => [gain.tick, ids(gain.methods)]),
    [
      ['several-units', ['peer-compare']],
      ['normal-period', ['own-baseline']],
      ['set-states', ['own-baseline']],
      ['slow', ['change-points']],
    ],
  );
});

test('nearest_agrees_with_the_tool', () => {
  for (const b of held) {
    const known = new Set(ids(b.catalog.cases));
    const groups = b.catalog.lists.equipment;
    const failures = ids(b.catalog.lists.goes_wrong);
    const asks = [];
    for (const group of groups) {
      asks.push({ group: group.id, fails: [] });
      for (const failure of failures) asks.push({ group: group.id, fails: [failure] });
      for (const kind of group.machines) {
        asks.push({ machine: kind.id, fails: [] });
        for (const failure of failures) asks.push({ machine: kind.id, fails: [failure] });
      }
    }
    for (const failure of failures) asks.push({ fails: [failure] });
    if (failures.length > 1) asks.push({ machine: groups[0].machines[0].id, fails: failures.slice(0, 2) });

    for (const ask of asks) {
      const args = ['like', '--all'];
      if (ask.machine) args.push('--machine', ask.machine);
      if (ask.group) args.push('--group', ask.group);
      for (const failure of ask.fails) args.push('--fails', failure);
      const tool = bandsOf(ea(b.dir, args)).map((band) => [band.by, band.ids.filter((id) => known.has(id))]);
      const page = model.nearest(b.catalog, ask).bands.filter((band) => band.by !== 'data').map((band) => [band.by, ids(band.cases)]);
      assert.deepEqual(page, tool, JSON.stringify(ask));
    }
  }
});

test('like_data_agrees_with_the_tool', (t) => {
  for (const b of held) {
    if (!nothingLeftOut(b)) {
      t.diagnostic('a case is left out of the export: the five nearest cannot be compared');
      continue;
    }
    let asked = 0;
    for (const record of b.catalog.records) {
      if (!(record.shape || []).length) continue;
      const tool = bandsOf(ea(b.dir, ['like', '--record', record.name])).filter((band) => band.by === 'data');
      const page = model.nearest(b.catalog, { ticks: record.shape }).bands.filter((band) => band.by === 'data');
      assert.deepEqual(page.map((band) => ids(band.cases)), tool.map((band) => band.ids), record.name);
      asked += 1;
    }
    assert.ok(asked > 0, 'no record with ticks was asked');
  }
  // Past the fifth, only the cases that share as many ticks as the fifth: five of the seven that share one.
  assert.equal(wide.catalog.cases.length, 9);
  assert.equal(wide.catalog.cases.filter((c) => !c.machine).length, 1);
  const cut = model.nearest(wide.catalog, { ticks: ['one-unit', 'normal-period', 'slow'] }).bands[0];
  assert.deepEqual(cut.shared.map((both) => both.length), [3, 2, 2, 2, 2]);
  assert.equal(cut.fit, 7);
  // And those that share as many as the fifth, beyond five: four share two, three share one.
  const ties = model.nearest(wide.catalog, { ticks: ['one-unit', 'slow'] }).bands[0];
  assert.deepEqual(ties.shared.map((both) => both.length), [2, 2, 2, 2, 1, 1]);
  // Each case listed carries the ticks it shares, in the order asked.
  const band = model.nearest(full.catalog, { ticks: ['normal-period', 'one-unit'] }).bands[0];
  assert.deepEqual(ids(band.cases), [PUMP, PRESS]);
  assert.deepEqual(band.shared, [['normal-period', 'one-unit'], ['one-unit']]);
  // Named by a machine or a failure with a case, there is no band of like data.
  assert.deepEqual(model.nearest(full.catalog, { machine: 'pump', ticks: ['one-unit'] }).bands.map((found) => found.by), ['machine', 'group']);
});

test('no_case_in_the_group_is_said', () => {
  const near = model.nearest(partial.catalog, { machine: 'press', fails: [] });
  assert.equal(near.sameGroup, false);
  assert.equal(near.group, 'forming-machines');
  assert.deepEqual(model.nearCases(near), []);
  assert.deepEqual(model.lessonsOf(partial.catalog, model.nearCases(near)), { rules: [], reviews: [] });
  // A group with a case says so, and no group asked says neither.
  assert.equal(model.nearest(partial.catalog, { machine: 'compressor', fails: [] }).sameGroup, true);
  assert.equal(model.nearest(partial.catalog, { fails: ['leak'] }).sameGroup, null);
  // The cases of another group, found by the failure, are not this group's.
  const byFailure = model.nearest(full.catalog, { machine: 'pump', fails: ['drift'] });
  assert.deepEqual(byFailure.bands.map((band) => [band.by, ids(band.cases)]), [
    ['machine', [PUMP]],
    ['group', []],
    ['fails', [PRESS]],
  ]);
});

test('lessons_are_those_of_the_nearest_cases_only', () => {
  const both = model.lessonsOf(full.catalog, model.nearCases(model.nearest(full.catalog, { machine: 'pump', fails: ['drift'] })));
  // Rules before review lines, and a rule that two cases added or extended once.
  assert.deepEqual(both.rules, [
    { rule: 'count-first', text: 'Count the units and the events before any statistics.', cases: [PUMP, PRESS] },
    { rule: 'name-the-unit', text: 'Say what one row is before comparing rows.', cases: [PRESS] },
  ]);
  assert.deepEqual(both.reviews, [
    { case: PUMP, text: 'The first rule counted the day of the change itself.' },
    { case: PRESS, text: 'The slow strokes were counted before the limit was written down.' },
  ]);
  const pumpOnly = model.lessonsOf(full.catalog, model.nearCases(model.nearest(full.catalog, { machine: 'pump', fails: [] })));
  assert.deepEqual(pumpOnly.rules.map((rule) => [rule.rule, rule.cases]), [['count-first', [PUMP]]]);
  assert.deepEqual(pumpOnly.reviews.map((review) => review.case), [PUMP]);
  // The cases of the band of like data are other machines: their lessons are not shown.
  const byData = model.nearest(full.catalog, { ticks: ['one-unit'] });
  assert.deepEqual(byData.bands.map((band) => band.by), ['data']);
  assert.deepEqual(model.nearCases(byData), []);
});

test('nothing_ticked', () => {
  assert.deepEqual(model.allowed(full.catalog, []), []);
  assert.deepEqual(model.oneShort(full.catalog, []), []);
  assert.deepEqual(model.nearest(full.catalog, { ticks: [] }).bands, []);
  assert.deepEqual(model.nearest(full.catalog, {}).bands, []);
  const answer = model.answerOf(full.catalog, { group: null, kind: null, other: '', fails: [], ticks: [] });
  assert.equal(answer.picked, false);
  assert.deepEqual(answer.allowed, []);
  assert.equal(model.answerOf(full.catalog, { fails: ['leak'], ticks: [] }).picked, true);
  // The bar at the foot of a small screen counts methods only once something is ticked.
  const bar = (answers, lang = 'en') => model.barText(words, lang, model.answerOf(full.catalog, answers));
  assert.equal(bar({}), words.en.allowedAsk);
  assert.equal(bar({}, 'ko'), words.ko.allowedAsk);
  assert.equal(bar({ kind: 'pump' }), 'cases 1');
  assert.equal(bar({ kind: 'pump', ticks: ['one-unit'] }), 'methods 0 · cases 1');
  assert.equal(bar({ kind: 'pump', ticks: ['one-unit', 'normal-period'] }), 'methods 1 · cases 1');
});

test('missing_files', () => {
  assert.deepEqual(plain.catalog, { missing: ['data-shape.json', 'like.json', 'lessons.json'] });
  assert.deepEqual(model.readCatalog({}).missing, Object.values(model.FILES));
  // A file that is not what it should be is missing too: nothing is drawn from it.
  assert.deepEqual(model.readCatalog({ ...full.files, like: [] }).missing, ['like.json']);
  assert.deepEqual(model.readCatalog({ ...full.files, lessons: { not: 'a list' } }).missing, ['lessons.json']);
  assert.equal(full.catalog.missing, undefined);
});

test('label_falls_back', () => {
  const labels = { machines: { pump: '펌프', press: '', compressor: 7 }, equipment: { 'fluid-machines': { title: '유체 기계' } }, data_shape: { ticks: { slow: '천천히' } } };
  assert.equal(model.label(labels, 'machines', 'pump', null, 'Pump'), '펌프');
  assert.equal(model.label(labels, 'equipment', 'fluid-machines', 'title', 'Fluid machines'), '유체 기계');
  assert.equal(model.label(labels, 'data_shape.ticks', 'slow', null, 'slowly'), '천천히');
  // An absent file, a missing id, an empty string, a missing field, a value that is no text.
  for (const none of [null, undefined, 'not an object', [], {}]) assert.equal(model.label(none, 'machines', 'pump', null, 'Pump'), 'Pump');
  assert.equal(model.label(labels, 'machines', 'lathe', null, 'Lathe'), 'Lathe');
  assert.equal(model.label(labels, 'machines', 'press', null, 'Press'), 'Press');
  assert.equal(model.label(labels, 'machines', 'compressor', null, 'Compressor'), 'Compressor');
  assert.equal(model.label(labels, 'equipment', 'fluid-machines', 'does', 'move a liquid'), 'move a liquid');
  assert.equal(model.label(labels, 'data_shape.questions', 'pace', null, 'How fast?'), 'How fast?');
  assert.equal(model.label(labels, 'machines', 'constructor', null, 'Constructor'), 'Constructor');
  // The names the page shows fall back the same way, id by id.
  const name = model.names(full.catalog, 'ko', labels);
  assert.equal(name.kind('pump'), '펌프');
  assert.equal(name.kind('press'), 'Press');
  assert.equal(name.group('forming-machines'), 'Forming machines');
  assert.equal(name.tick('slow'), '천천히');
  assert.equal(name.tick('one-unit'), 'one machine');
  // A case whose tags were never written has no machine kind: nothing is shown for it.
  assert.equal(name.kind(undefined), '');
  assert.equal(name.fail(null), '');
  // In English the label file is not used at all.
  assert.equal(model.names(full.catalog, 'en', labels).kind('pump'), 'Pump');
});

/** A label for every id the page can show from this catalog. */
function completeLabels(catalog) {
  const labels = { equipment: {}, machines: {}, goes_wrong: {}, data_shape: { questions: {}, ticks: {} }, methods: {}, rules: {} };
  for (const group of catalog.lists.equipment) {
    labels.equipment[group.id] = { title: `군 ${group.id}`, does: `하는 일 ${group.id}` };
    for (const kind of group.machines) labels.machines[kind.id] = `설비 ${kind.id}`;
  }
  for (const item of catalog.lists.goes_wrong) labels.goes_wrong[item.id] = { title: `문제 ${item.id}`, means: `뜻 ${item.id}` };
  for (const question of catalog.dataShape) {
    labels.data_shape.questions[question.question] = `질문 ${question.question}`;
    for (const tick of question.ticks) labels.data_shape.ticks[tick.id] = `항목 ${tick.id}`;
  }
  for (const method of catalog.methods) labels.methods[method.id] = { title: `방법 ${method.id}`, when: `조건 ${method.id}` };
  for (const lesson of catalog.lessons) if (lesson.rule) labels.rules[lesson.rule] = `규칙 ${lesson.rule}`;
  return labels;
}

test('every_shown_id_has_a_korean_label', () => {
  const labels = completeLabels(full.catalog);
  assert.deepEqual(model.missingLabels(full.catalog, labels), []);
  delete labels.machines.pump;
  delete labels.methods['change-points'].when;
  delete labels.data_shape.ticks.slow;
  labels.rules['count-first'] = ' ';
  assert.deepEqual(model.missingLabels(full.catalog, labels), ['machines.pump', 'data_shape.ticks.slow', 'methods.change-points.when', 'rules.count-first']);
  assert.ok(model.missingLabels(full.catalog, null).length > 10);
  if (process.env.EA_TRY_LABELS) {
    assert.ok(other, 'EA_TRY_LABELS needs EA_TRY_ROOT');
    const real = JSON.parse(fs.readFileSync(path.resolve(process.env.EA_TRY_LABELS), 'utf8'));
    assert.deepEqual(model.missingLabels(other.catalog, real), []);
  }
});

test('the_brief_carries_the_answers_and_no_more', () => {
  const answers = { group: 'fluid-machines', kind: 'pump', other: '', fails: ['leak'], ticks: ['normal-period', 'one-unit'] };
  const text = model.brief(full.catalog, answers, 'en', words, null);
  const lines = text.split('\n');
  assert.ok(lines.includes('Machine: Fluid machines / Pump'), text);
  assert.ok(lines.includes('What goes wrong: Leak'), text);
  // The ticks are in the order of the list, whatever the order they were picked in.
  assert.ok(lines.includes('What the data has: one machine, a period known to be normal'), text);
  assert.ok(lines.includes('- The machine against its own baseline'), text);
  assert.ok(lines.includes('- Count the units and the events before any statistics. (From: Pump seal (Pump))'), text);
  assert.ok(lines.includes('- Pump seal (Pump): 2 hypotheses, supported 1, rejected 0, cannot tell 1'), text);
  assert.ok(text.includes(words.en.briefAsk), text);
  assert.match(words.en.briefAsk, /before looking at the data/);
  // The press case is not near a leaking pump: nothing of it is carried away.
  for (const far of [PRESS, 'Press drift', 'Say what one row is', 'slow strokes']) assert.ok(!text.includes(far), far);
  assert.ok(!text.includes('undefined') && !/\{[a-z]+\}/.test(text), text);

  // In Korean, with labels where there are some and English where there are none.
  const korean = model.brief(full.catalog, answers, 'ko', words, { machines: { pump: '펌프' }, goes_wrong: { leak: { title: '누설' } } });
  assert.ok(korean.split('\n').includes('설비: Fluid machines / 펌프'), korean);
  assert.ok(korean.split('\n').includes('문제: 누설'), korean);
  assert.ok(korean.includes(words.ko.briefAsk), korean);
  assert.ok(!korean.includes('undefined') && !/\{[a-z]+\}/.test(korean), korean);

  // A machine whose group has no closed case, found by its failure alone: the text says the cases
  // are other machines, and each rule says which case left it.
  const far = model.brief(partial.catalog, { group: 'forming-machines', kind: 'press', other: '', fails: ['leak'], ticks: [] }, 'en', words, null).split('\n');
  assert.ok(far.includes('Machine: Forming machines / Press'), far.join('\n'));
  assert.equal(far[far.indexOf(words.en.briefNear) + 1], `- ${words.en.briefOtherMachines}`);
  assert.ok(far.includes('- Count the units and the events before any statistics. (From: Pump seal (Pump))'), far.join('\n'));
  // With a case in the group, that line is not there.
  assert.ok(!lines.includes(`- ${words.en.briefOtherMachines}`));

  // Nothing picked, and a machine that is not on the list.
  const empty = model.brief(full.catalog, { group: null, kind: null, other: '', fails: [], ticks: [] }, 'en', words, null);
  assert.ok(empty.split('\n').includes('Machine: not picked'), empty);
  assert.ok(empty.includes(words.en.briefNoNear), empty);
  const unlisted = model.brief(full.catalog, { group: 'forming-machines', kind: 'other', other: '  Lathe 5  ', fails: [], ticks: [] }, 'en', words, null);
  assert.ok(unlisted.split('\n').includes('Machine: Forming machines / Lathe 5'), unlisted);
});

test('request_link_encodes', () => {
  const hard = ['CNC 선반 & 5축 #2', '100% duty <b>"press"</b>', "a+b=c?d&e=f;g'h", '프레스 라인 3호기', '가'.repeat(5000), 'x'.repeat(5000)];
  for (const lang of ['en', 'ko']) {
    for (const typed of hard) {
      const answers = { group: 'forming-machines', kind: 'other', other: typed, fails: ids(full.catalog.lists.goes_wrong), ticks: full.catalog.dataShape.flatMap((q) => ids(q.ticks)) };
      const link = model.requestLink(full.catalog, answers, lang, words, completeLabels(full.catalog));
      const url = new URL(link);
      assert.equal(url.origin + url.pathname, 'https://github.com/ie-on-ai/engineer-ontology/discussions/new');
      assert.equal(url.searchParams.get('category'), 'ideas');
      const name = Array.from(typed).slice(0, 200).join('');
      assert.equal(url.searchParams.get('title'), words[lang].requestTitle.replace('{name}', name));
      assert.ok(url.searchParams.get('body').includes(name), typed.slice(0, 40));
      assert.ok(link.length < 6000, `${link.length} characters`);
    }
  }
  // A catalog with long lists, everything picked, in Korean: the address stays short enough to
  // open, by naming the failures and the ticks by their ids, and still carries the name typed.
  const many = (n, word) => Array.from({ length: n }, (_, i) => ({ id: `${word}-${i + 1}`, title: `${word} ${i + 1}`, means: 'made up' }));
  const long = model.readCatalog({
    ...full.files,
    lists: { ...full.files.lists, goes_wrong: many(20, 'failure') },
    dataShape: [{ question: 'all', asks: 'Which?', ticks: many(40, 'tick') }],
  });
  const longLabels = completeLabels(long);
  for (const id of Object.keys(longLabels.data_shape.ticks)) longLabels.data_shape.ticks[id] = `데이터에 있는 아주 긴 항목 이름 ${id}`;
  const everything = { group: 'forming-machines', kind: 'other', other: '가'.repeat(5000), fails: ids(long.lists.goes_wrong), ticks: long.tickOrder };
  const longLink = model.requestLink(long, everything, 'ko', words, longLabels);
  assert.ok(longLink.length < 6000, `${longLink.length} characters`);
  const longBody = new URL(longLink).searchParams.get('body');
  assert.ok(longBody.includes('가'.repeat(200)) && !longBody.includes('가'.repeat(201)));
  assert.ok(longBody.includes('tick-40') && !longBody.includes('아주 긴 항목'), longBody);
  // With little picked, the same catalog's request names what was picked in words.
  const few = model.requestLink(long, { ...everything, other: 'Lathe', ticks: ['tick-1'] }, 'ko', words, longLabels);
  assert.ok(new URL(few).searchParams.get('body').includes('데이터에 있는 아주 긴 항목 이름 tick-1'));
  // A line break cannot be in a title: it goes as a space, and the name is trimmed.
  const broken = model.requestLink(full.catalog, { group: 'forming-machines', kind: 'other', other: '  Press\r\n  line 3 ', fails: [], ticks: [] }, 'en', words, null);
  assert.equal(new URL(broken).searchParams.get('title'), 'A case for: Press line 3');
  // A kind on the list goes by its name, and nothing picked by the words for it.
  const listed = model.requestLink(full.catalog, { group: 'fluid-machines', kind: 'compressor', other: 'ignored', fails: [], ticks: [] }, 'en', words, null);
  assert.equal(new URL(listed).searchParams.get('title'), 'A case for: Compressor');
  assert.ok(!listed.includes('ignored'));
  const none = model.requestLink(full.catalog, { group: null, kind: null, other: '', fails: [], ticks: [] }, 'en', words, null);
  assert.equal(new URL(none).searchParams.get('title'), 'A case for: Mine is not listed');
});

test('the_two_languages_have_the_same_words', () => {
  assert.deepEqual(Object.keys(words.ko).sort(), Object.keys(words.en).sort());
  const places = (text) => (text.match(/\{[a-z]+\}/g) || []).sort();
  for (const key of Object.keys(words.en)) {
    assert.equal(typeof words.en[key], 'string', key);
    assert.equal(typeof words.ko[key], 'string', key);
    assert.deepEqual(places(words.ko[key]), places(words.en[key]), key);
    if (!model.MAY_BE_EMPTY.includes(key)) {
      assert.ok(words.en[key].trim() && words.ko[key].trim(), `${key} is empty`);
    }
  }
  assert.equal(model.say(words, 'ko', 'usedBy', { n: 3 }), words.ko.usedBy.replace('{n}', '3'));
  assert.equal(model.say(words, 'fr', 'title'), words.en.title);
  assert.equal(model.say({ ko: {}, en: words.en }, 'ko', 'title'), words.en.title);
});

test('the_example_must_be_on_the_lists', () => {
  const setup = {
    example: { title: { en: 'a pump that leaks', ko: '새는 펌프' }, machine: 'pump', fails: ['leak'], ticks: ['one-unit', 'normal-period'] },
    cases_at: 'https://example.org/books/cases/',
  };
  assert.deepEqual(model.readSetup(full.catalog, setup), {
    example: { title: { en: 'a pump that leaks', ko: '새는 펌프' }, group: 'fluid-machines', kind: 'pump', fails: ['leak'], ticks: ['one-unit', 'normal-period'] },
    casesAt: 'https://example.org/books/cases/',
  });
  // No file, a file that is not an object, an id that is on no list, a link that is not https.
  for (const none of [null, undefined, [], 'text']) assert.deepEqual(model.readSetup(full.catalog, none), { example: null, casesAt: null });
  assert.equal(model.readSetup(full.catalog, { example: { ...setup.example, machine: 'lathe' } }).example, null);
  assert.equal(model.readSetup(full.catalog, { example: { ...setup.example, ticks: ['one-unit', 'nope'] } }).example, null);
  assert.equal(model.readSetup(full.catalog, { example: { ...setup.example, fails: ['nope'] } }).example, null);
  assert.equal(model.readSetup(full.catalog, { example: { ...setup.example, title: { en: 'only English' } } }).example, null);
  for (const bad of ['http://example.org/', 'javascript:alert(1)', '//example.org/', 7]) assert.equal(model.readSetup(full.catalog, { cases_at: bad }).casesAt, null);
  // A workbench's own setup file must not be dropped unseen for an id that is on no list.
  if (process.env.EA_TRY_SETUP) {
    assert.ok(other, 'EA_TRY_SETUP needs EA_TRY_ROOT');
    const real = JSON.parse(fs.readFileSync(path.resolve(process.env.EA_TRY_SETUP), 'utf8'));
    const read = model.readSetup(other.catalog, real);
    if (real.example !== undefined) assert.ok(read.example, 'the example names an id that is on no list, or lacks a title');
    if (real.cases_at !== undefined) assert.ok(read.casesAt, 'cases_at is not an https address');
  }
});

test('the_page_asks_for_nothing_after_it_has_loaded', () => {
  const PAGE = ['index.html', 'styles.css', 'app.js', 'model.js', 'words.js'];
  const read = (name) => fs.readFileSync(path.join(HERE, name), 'utf8');
  const count = (text, part) => text.split(part).length - 1;
  const html = read('index.html');
  const app = read('app.js');
  const all = PAGE.map(read).join('\n');

  // The policy lets the page read its own folder's files and nothing else, and run no script or
  // style that is not a file of its own.
  const policy = /<meta http-equiv="Content-Security-Policy" content="([^"]*)">/.exec(html);
  assert.equal(policy && policy[1], "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'");
  assert.deepEqual([...html.matchAll(/<script[^>]*>/g)].map((tag) => tag[0]), [
    '<script defer src="./model.js">',
    '<script defer src="./words.js">',
    '<script defer src="./app.js">',
  ]);
  assert.equal(count(html, '<link rel="stylesheet" href="./styles.css">'), 1);
  assert.ok(!/<style|\sstyle=|\son[a-z]+=/.test(html), 'a style or a handler is written in the page');
  assert.ok(!/\sstyle=|\son[a-z]+=/.test(app), 'the script writes a style or a handler into its markup');

  // The only address in the page's files is the repository's, which the engineer opens by hand.
  for (const name of PAGE) {
    for (const found of read(name).matchAll(/https?:\/\/[^\s'"`<>)\\]*/g)) assert.equal(found[0], model.REPOSITORY, `${name}: ${found[0]}`);
  }

  // One request for each file of the catalog, at the start, and no way to make another.
  assert.equal(count(all, 'fetch('), 1);
  const body = (name) => new RegExp(`\\n  async function ${name}\\(\\) \\{\\n([\\s\\S]*?)\\n  \\}\\n`).exec(app);
  assert.ok(body('loadCatalog') && body('loadCatalog')[1].includes('fetch('), 'fetch is not in loadCatalog');
  assert.equal(count(app, 'loadCatalog('), 2, 'loadCatalog is defined once and called once');
  assert.ok(body('start') && body('start')[1].includes('await loadCatalog()'), 'start does not call loadCatalog');
  assert.equal(count(app, 'start('), 2, 'start is defined once and called once');
  const banned = ['XMLHttpRequest', 'sendBeacon', 'WebSocket', 'EventSource', 'import(', '<img', 'new Image', '.src =', '<iframe', '<form', '<object', '<embed', 'url(', '@import'];
  const kept = ['localStorage', 'sessionStorage', 'document.cookie', 'indexedDB', 'serviceWorker', 'window.open', 'location.assign', 'location.replace', 'location.href ='];
  for (const part of [...banned, ...kept]) assert.ok(!all.includes(part), `${part} is in the page`);
});
