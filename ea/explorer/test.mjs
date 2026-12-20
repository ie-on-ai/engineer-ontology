import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

import model from './model.js';
const {
  ALL_LAYERS,
  buildCatalog,
  buildTourStops,
  computeForceLayout,
  filterCases,
  getNeighborhood,
  getPeerCases,
  localizeValue,
  normalizeLang,
  normalizeTheme,
  resolveMedia,
  searchCatalog,
} = model;

const HERE = path.dirname(fileURLToPath(import.meta.url));
const EA_DIR = path.resolve(HERE, '..');
const WORKSPACE_ROOT = path.resolve(EA_DIR, '..');
const FIXTURE_BOOKS = path.join(EA_DIR, 'tests', 'fixtures', 'books');

function runEaExport(rootDir) {
  if (process.env.EA_BIN) {
    return execFileSync(process.env.EA_BIN, ['--root', rootDir, 'export'], {
      cwd: WORKSPACE_ROOT,
      encoding: 'utf8',
    });
  }
  return execFileSync('cargo', ['run', '--quiet', '--bin', 'ea', '--', '--root', rootDir, 'export'], {
    cwd: WORKSPACE_ROOT,
    encoding: 'utf8',
  });
}

function makeFixtureCopy() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ea-explorer-test-'));
  fs.cpSync(FIXTURE_BOOKS, dir, { recursive: true });
  return dir;
}

function readExported(rootDir, extras = {}) {
  const load = (name) => JSON.parse(fs.readFileSync(path.join(rootDir, 'export', name), 'utf8'));
  return {
    cases: load('cases.json'),
    records: load('records.json'),
    methods: load('methods.json'),
    hypotheses: load('hypotheses.json'),
    lists: load('lists.json'),
    rules: load('rules.json'),
    ...extras,
  };
}

function editJson(filePath, mutator) {
  const parsed = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  mutator(parsed);
  fs.writeFileSync(filePath, `${JSON.stringify(parsed, null, 2)}\n`);
}

test('default publish gate hides unpublished cases and rules while keeping empty matrix groups', () => {
  const dir = makeFixtureCopy();
  try {
    // Give the left-out press case a private rule and an extension of count-first.
    editJson(path.join(dir, 'cases', '2026-01-12-press-drift', 'tags.json'), (tags) => {
      tags.rules_added = ['press-only-rule'];
      tags.rules_extended = ['count-first'];
    });

    runEaExport(dir);
    const catalog = buildCatalog(readExported(dir));

    assert.equal(catalog.counts.cases, 1);
    assert.ok(catalog.casesById.has('2026-01-05-pump-seal'));
    assert.ok(!catalog.casesById.has('2026-01-12-press-drift'));

    // Rule anti-leak: press-only-rule is hidden and count-first.extendedBy is empty.
    assert.equal(catalog.counts.rules, 1);
    assert.ok(!catalog.rulesById.has('press-only-rule'));
    const countFirst = catalog.nodesById.get('rule:count-first');
    assert.deepEqual(countFirst.addedBy, ['2026-01-05-pump-seal']);
    assert.deepEqual(countFirst.extendedBy, []);

    // Coverage matrix still renders empty forming-machines group from lists.json.
    const rowIds = catalog.matrix.rows.map((r) => r.id);
    assert.deepEqual(rowIds, ['fluid-machines', 'forming-machines']);
    assert.deepEqual(catalog.matrix.rows[0].cells[2], ['2026-01-05-pump-seal']);
    assert.deepEqual(catalog.matrix.rows[1].caseIds, []);
    assert.equal(catalog.matrix.populatedCells, 1);
    assert.equal(catalog.matrix.totalCells, 10);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('all-published catalog builds four-layer graph, synced matrix, peer queries, search, and deterministic layout', () => {
  const dir = makeFixtureCopy();
  try {
    editJson(path.join(dir, 'datasets', 'press-a.json'), (d) => {
      d.publish = { decision: 'yes', date: '2026-01-13' };
    });
    editJson(path.join(dir, 'datasets', 'press-b.json'), (d) => {
      d.publish = { decision: 'yes', date: '2026-01-13' };
    });
    editJson(path.join(dir, 'cases', '2026-01-12-press-drift', 'tags.json'), (tags) => {
      tags.rules_added = ['press-only-rule'];
      tags.rules_extended = ['count-first'];
    });

    runEaExport(dir);
    const catalog = buildCatalog(readExported(dir));

    assert.equal(catalog.counts.cases, 2);
    assert.equal(catalog.counts.hypotheses, 5);
    assert.equal(catalog.counts.methods, 3);
    assert.equal(catalog.counts.rules, 2);

    // Check method notes on edge.
    const baselineEdge = catalog.edges.find(
      (e) => e.kind === 'method' && e.caseId === '2026-01-05-pump-seal' && e.methodId === 'own-baseline',
    );
    assert.equal(baselineEdge.note, 'against the first week');

    // Check rule added (solid) vs extended (dashed) edges.
    const addedEdge = catalog.edges.find(
      (e) => e.kind === 'rule' && e.ruleId === 'count-first' && e.relation === 'added',
    );
    const extendedEdge = catalog.edges.find(
      (e) => e.kind === 'rule' && e.ruleId === 'count-first' && e.relation === 'extended',
    );
    assert.equal(addedEdge.caseId, '2026-01-05-pump-seal');
    assert.equal(extendedEdge.caseId, '2026-01-12-press-drift');

    // Matrix filtering.
    assert.deepEqual([...filterCases(catalog, { group: 'fluid-machines' })], ['case:2026-01-05-pump-seal']);
    assert.deepEqual([...filterCases(catalog, { question: 5 })], ['case:2026-01-12-press-drift']);
    assert.deepEqual([...filterCases(catalog, { group: 'forming-machines', question: 2 })], []);

    // Peer queries across kinds, methods, and rules.
    const showsPeers = getPeerCases(catalog, { type: 'kind', id: 'shows' }).map((c) => c.rawId);
    assert.deepEqual(showsPeers, ['2026-01-05-pump-seal', '2026-01-12-press-drift']);
    const baselinePeers = getPeerCases(catalog, { type: 'method', id: 'own-baseline' }).map((c) => c.rawId);
    assert.deepEqual(baselinePeers, ['2026-01-05-pump-seal']);
    const rulePeers = getPeerCases(catalog, { type: 'rule', id: 'count-first' }).map((c) => c.rawId);
    assert.deepEqual(rulePeers, ['2026-01-05-pump-seal', '2026-01-12-press-drift']);

    // 1-hop neighborhood respects active layers.
    const fullHood = getNeighborhood(catalog, 'case:2026-01-05-pump-seal', new Set(ALL_LAYERS));
    assert.ok(fullHood.nodeIds.has('kind:shows'));
    assert.ok(fullHood.nodeIds.has('method:own-baseline'));
    assert.ok(fullHood.nodeIds.has('rule:count-first'));

    const noRulesHood = getNeighborhood(catalog, 'case:2026-01-05-pump-seal', new Set(['case', 'kind', 'method']));
    assert.ok(!noRulesHood.nodeIds.has('rule:count-first'));

    // Search across case fields, hypothesis deciding_text, method notes, and rules.
    assert.ok(searchCatalog(catalog, '0.9 A').some((h) => h.nodeId === 'case:2026-01-05-pump-seal'));
    assert.ok(searchCatalog(catalog, 'first week').some((h) => h.nodeId === 'method:own-baseline'));
    assert.ok(searchCatalog(catalog, 'press-only-rule').some((h) => h.nodeId === 'rule:press-only-rule'));
    assert.ok(searchCatalog(catalog, 'ram').some((h) => h.nodeId === 'case:2026-01-12-press-drift'));

    // Deterministic seeded layout produces identical coordinates across calls.
    const posA = computeForceLayout(catalog.nodes, catalog.edges, { width: 860, height: 660 });
    const posB = computeForceLayout(catalog.nodes, catalog.edges, { width: 860, height: 660 });
    assert.equal(posA.size, catalog.nodes.length);
    for (const node of catalog.nodes) {
      assert.deepEqual(posA.get(node.id), posB.get(node.id));
      assert.ok(Number.isFinite(posA.get(node.id).x));
      assert.ok(Number.isFinite(posA.get(node.id).y));
    }

    // Derived default tour stops include overview, coverage, case, shared hub, and rule.
    assert.ok(catalog.tourStops.length >= 4);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('resolveMedia follows case -> part -> machine -> group precedence and preserves fallback', () => {
  const base = {
    cases: [
      {
        id: '2026-01-05-pump-seal',
        short: 'Pump seal',
        title: 'Pump seal case',
        status: 'done',
        questions: [2],
        machine: 'pump',
        group: 'fluid-machines',
        part: 'shaft seal',
        parts: ['shaft-seal'],
        goes_wrong: ['leak'],
        faults_from: ['in-service'],
        hold_back: ['by-time'],
        methods: ['own-baseline'],
        records: ['pump-a'],
        hypotheses: 1,
        supported: 1,
        rejected: 0,
        cannot_tell: 0,
      },
    ],
    records: [],
    methods: [],
    hypotheses: [],
    lists: {
      equipment: [
        { id: 'fluid-machines', title: 'Fluid machines', does: 'move a liquid', machines: [{ id: 'pump', title: 'pump' }] },
      ],
      hypothesis_kinds: [],
      parts: [{ id: 'shaft-seal', title: 'shaft seal', machines: ['pump'] }],
      goes_wrong: [],
      faults_from: [],
      hold_back: [],
    },
    rules: [],
  };

  // 1. Case wins over part, machine, group.
  const c1 = buildCatalog({
    ...base,
    media: {
      cases: { '2026-01-05-pump-seal': { src: 'case.gif', fallback: 'case.png', caption: 'Case clip' } },
      parts: { 'shaft-seal': { src: 'part.gif' } },
      machines: { pump: { src: 'machine.gif' } },
      groups: { 'fluid-machines': { src: 'group.gif' } },
    },
  });
  const m1 = resolveMedia(c1, c1.casesById.get('2026-01-05-pump-seal'));
  assert.equal(m1.matchedBy, 'case');
  assert.equal(m1.src, 'case.gif');
  assert.equal(m1.fallback, 'case.png');

  // 2. Part wins when case entry absent.
  const c2 = buildCatalog({
    ...base,
    media: {
      parts: { 'shaft-seal': { src: 'part.gif', caption: 'Seal cross-section' } },
      machines: { pump: { src: 'machine.gif' } },
      groups: { 'fluid-machines': { src: 'group.gif' } },
    },
  });
  const m2 = resolveMedia(c2, c2.casesById.get('2026-01-05-pump-seal'));
  assert.equal(m2.matchedBy, 'part');
  assert.equal(m2.src, 'part.gif');

  // 3. Machine wins when case and part absent.
  const c3 = buildCatalog({
    ...base,
    media: {
      machines: { pump: { src: 'machine.gif' } },
      groups: { 'fluid-machines': { src: 'group.gif' } },
    },
  });
  const m3 = resolveMedia(c3, c3.casesById.get('2026-01-05-pump-seal'));
  assert.equal(m3.matchedBy, 'machine');
  assert.equal(m3.src, 'machine.gif');

  // 4. Group fallback when case, part, machine absent.
  const c4 = buildCatalog({
    ...base,
    media: {
      groups: { 'fluid-machines': { src: 'group.gif' } },
    },
  });
  const m4 = resolveMedia(c4, c4.casesById.get('2026-01-05-pump-seal'));
  assert.equal(m4.matchedBy, 'group');
  assert.equal(m4.src, 'group.gif');

  // 5. Null when no media manifest or no matching key.
  const c5 = buildCatalog({ ...base, media: { machines: { compressor: { src: 'comp.gif' } } } });
  assert.equal(resolveMedia(c5, c5.casesById.get('2026-01-05-pump-seal')), null);
});

test('bilingual localization resolves EN/KO media and tour stops with EN default and plain-string fallback', () => {
  assert.equal(normalizeLang(undefined), 'en');
  assert.equal(normalizeLang('en-US'), 'en');
  assert.equal(normalizeLang('ko'), 'ko');
  assert.equal(normalizeLang('ko-KR'), 'ko');

  assert.equal(localizeValue('Plain title', 'ko'), 'Plain title');
  assert.equal(localizeValue({ en: 'English', ko: '한국어' }, 'en'), 'English');
  assert.equal(localizeValue({ en: 'English', ko: '한국어' }, 'ko'), '한국어');
  assert.equal(localizeValue({ en: 'Only English' }, 'ko'), 'Only English');

  const rawInput = {
    cases: [
      {
        id: '2026-01-05-pump-seal',
        short: 'Pump seal',
        title: 'Pump seal case',
        status: 'done',
        questions: [2],
        machine: 'pump',
        group: 'fluid-machines',
        part: 'shaft seal',
        parts: ['shaft-seal'],
        goes_wrong: ['leak'],
        faults_from: ['in-service'],
        hold_back: ['by-time'],
        methods: ['own-baseline'],
        records: ['pump-a'],
        hypotheses: 1,
        supported: 1,
        rejected: 0,
        cannot_tell: 0,
      },
    ],
    records: [],
    methods: [],
    hypotheses: [],
    lists: {
      equipment: [
        { id: 'fluid-machines', title: 'Fluid machines', does: 'move a liquid', machines: [{ id: 'pump', title: 'pump' }] },
      ],
      hypothesis_kinds: [],
      parts: [{ id: 'shaft-seal', title: 'shaft seal', machines: ['pump'] }],
      goes_wrong: [],
      faults_from: [],
      hold_back: [],
    },
    rules: [],
    media: {
      cases: {
        '2026-01-05-pump-seal': {
          src: { en: 'pump-en.gif', ko: 'pump-ko.gif' },
          alt: 'Shaft seal figure',
          alt_ko: '축 씰 도판',
          caption: { en: 'English caption', ko: '한국어 캡션' },
          fallback: { en: 'pump-en.png', ko: 'pump-ko.png' },
        },
      },
      parts: {
        'shaft-seal': {
          src: 'seal.png',
          caption: 'Plain string fallback',
        },
      },
    },
    tour: [
      {
        title: { en: 'Overview', ko: '개요' },
        caption: 'English tour caption',
        caption_ko: '한국어 투어 설명',
        select: 'case:2026-01-05-pump-seal',
        filter: null,
        layers: ['case'],
      },
    ],
  };

  const catalog = buildCatalog(rawInput);

  const caseNode = catalog.casesById.get('2026-01-05-pump-seal');
  const enMedia = resolveMedia(catalog, caseNode, 'en');
  assert.equal(enMedia.src, 'pump-en.gif');
  assert.equal(enMedia.alt, 'Shaft seal figure');
  assert.equal(enMedia.caption, 'English caption');
  assert.equal(enMedia.fallback, 'pump-en.png');

  const koMedia = resolveMedia(catalog, caseNode, 'ko');
  assert.equal(koMedia.src, 'pump-ko.gif');
  assert.equal(koMedia.alt, '축 씰 도판');
  assert.equal(koMedia.caption, '한국어 캡션');
  assert.equal(koMedia.fallback, 'pump-ko.png');

  // Plain-string entries still work unchanged in both languages.
  const plainMedia = resolveMedia(catalog, { layer: 'part', part: 'shaft-seal' }, 'ko');
  assert.equal(plainMedia.src, 'seal.png');
  assert.equal(plainMedia.caption, 'Plain string fallback');

  // Custom tour.json bilingual resolution.
  const enTour = buildTourStops(catalog, 'en');
  const koTour = buildTourStops(catalog, 'ko');
  assert.equal(enTour[0].title, 'Overview');
  assert.equal(enTour[0].caption, 'English tour caption');
  assert.equal(koTour[0].title, '개요');
  assert.equal(koTour[0].caption, '한국어 투어 설명');

  // Auto-generated default tour stops also localize to Korean.
  const autoCatalog = buildCatalog({ ...rawInput, media: null, tour: null });
  const autoEn = buildTourStops(autoCatalog, 'en');
  const autoKo = buildTourStops(autoCatalog, 'ko');
  assert.equal(autoEn[0].title, 'Publishable catalog overview');
  assert.equal(autoKo[0].title, '공개 카탈로그 개요');
  assert.match(autoKo[0].caption, /사례 1건/);
});

test('theme-aware media resolution picks src_dark or { light, dark } in dark mode and falls back cleanly', () => {
  assert.equal(normalizeTheme(undefined), 'light');
  assert.equal(normalizeTheme('LIGHT'), 'light');
  assert.equal(normalizeTheme('dark'), 'dark');
  assert.equal(normalizeTheme('DARK'), 'dark');

  const baseInput = {
    cases: [
      {
        id: '2026-01-05-pump-seal',
        short: 'Pump seal',
        title: 'Pump seal case',
        status: 'done',
        questions: [2],
        machine: 'pump',
        group: 'fluid-machines',
        part: 'shaft seal',
        parts: ['shaft-seal'],
        goes_wrong: ['leak'],
        faults_from: ['in-service'],
        hold_back: ['by-time'],
        methods: ['own-baseline'],
        records: ['pump-a'],
        hypotheses: 1,
        supported: 1,
        rejected: 0,
        cannot_tell: 0,
      },
    ],
    records: [],
    methods: [],
    hypotheses: [],
    lists: {
      equipment: [
        { id: 'fluid-machines', title: 'Fluid machines', does: 'move a liquid', machines: [{ id: 'pump', title: 'pump' }] },
      ],
      hypothesis_kinds: [],
      parts: [{ id: 'shaft-seal', title: 'shaft seal', machines: ['pump'] }],
      goes_wrong: [],
      faults_from: [],
      hold_back: [],
    },
    rules: [],
    media: {
      cases: {
        '2026-01-05-pump-seal': {
          src: 'pump-light.png',
          src_dark: 'pump-dark.png',
          fallback: { light: { en: 'fb-en.png', ko: 'fb-ko.png' }, dark: { en: 'fb-dark-en.png', ko: 'fb-dark-ko.png' } },
          alt: 'Pump figure',
        },
      },
      parts: {
        'shaft-seal': {
          src: { light: 'seal-light.png', dark: 'seal-dark.png' },
        },
      },
      machines: {
        pump: {
          src: 'light-only.png',
        },
      },
    },
  };

  const catalog = buildCatalog(baseInput);
  const caseNode = catalog.casesById.get('2026-01-05-pump-seal');

  const lightRes = resolveMedia(catalog, caseNode, 'en', 'light');
  assert.equal(lightRes.src, 'pump-light.png');
  assert.equal(lightRes.fallback, 'fb-en.png');
  assert.equal(lightRes.themeMatched, 'light');

  const darkRes = resolveMedia(catalog, caseNode, 'ko', 'dark');
  assert.equal(darkRes.src, 'pump-dark.png');
  assert.equal(darkRes.fallback, 'fb-dark-ko.png');
  assert.equal(darkRes.themeMatched, 'dark');

  const partDark = resolveMedia(catalog, { layer: 'part', part: 'shaft-seal' }, 'en', 'dark');
  assert.equal(partDark.src, 'seal-dark.png');
  assert.equal(partDark.themeMatched, 'dark');

  const lightOnlyDark = resolveMedia(catalog, { layer: 'machine', machine: 'pump' }, 'en', 'dark');
  assert.equal(lightOnlyDark.src, 'light-only.png');
  assert.equal(lightOnlyDark.themeMatched, 'light');
});
