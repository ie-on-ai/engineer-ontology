/**
 * Pure data model for the EA Graph & Coverage Explorer.
 *
 * Parses the six files written by `ea export` plus optional `media.json` and
 * `tour.json` manifests into a typed four-layer graph, coverage matrix,
 * instant search index, 1-hop neighborhood queries, peer-case queries,
 * media lookup, tour stops, and a deterministic seeded force layout.
 *
 * Zero DOM dependencies: runs identically in browsers (including `file://`) and Node tests.
 */

((globalScope) => {
  'use strict';

const QUESTIONS = [1, 2, 3, 4, 5];
const UNGROUPED_ID = '__ungrouped__';
const ALL_LAYERS = ['case', 'kind', 'method', 'rule'];

const REQUIRED_FILES = [
  'cases.json',
  'records.json',
  'methods.json',
  'hypotheses.json',
  'lists.json',
  'rules.json',
];

const OPTIONAL_FILES = ['media.json', 'tour.json'];
const SUPPORTED_LANGS = ['en', 'ko'];
const SUPPORTED_THEMES = ['light', 'dark'];

function normalizeLang(lang) {
  return typeof lang === 'string' && lang.trim().toLowerCase().startsWith('ko') ? 'ko' : 'en';
}

function normalizeTheme(theme) {
  return typeof theme === 'string' && theme.trim().toLowerCase() === 'dark' ? 'dark' : 'light';
}

/**
 * Resolve either a plain string or a `{ en, ko }` map for the requested language,
 * falling back cleanly to English and any available non-empty entry.
 */
function localizeValue(value, lang = 'en') {
  if (typeof value === 'string') return value.trim();
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    const code = normalizeLang(lang);
    const direct = normalizeText(value[code]);
    if (direct) return direct;
    const en = normalizeText(value.en);
    if (en) return en;
    const ko = normalizeText(value.ko);
    if (ko) return ko;
    for (const candidate of Object.values(value)) {
      const text = normalizeText(candidate);
      if (text) return text;
    }
  }
  return '';
}

function localizeField(obj, field, lang = 'en') {
  if (!obj || typeof obj !== 'object') return '';
  const code = normalizeLang(lang);
  if (code !== 'en') {
    const suffixed = normalizeText(obj[`${field}_${code}`]);
    if (suffixed) return suffixed;
  }
  return localizeValue(obj[field], code);
}

/**
 * Resolve a media field (`src` / `fallback`) across theme (`light` | `dark`)
 * and language (`en` | `ko`), returning both the resolved value and whether a
 * dark-mode asset matched directly.
 */
function localizeThemedField(obj, field, lang = 'en', theme = 'light') {
  if (!obj || typeof obj !== 'object') return { value: '', matchedTheme: 'light' };
  const themeCode = normalizeTheme(theme);
  if (themeCode === 'dark') {
    const darkSuffixed = localizeField(obj, `${field}_dark`, lang);
    if (darkSuffixed) return { value: darkSuffixed, matchedTheme: 'dark' };
  }
  const raw = obj[field];
  if (raw && typeof raw === 'object' && !Array.isArray(raw) && ('light' in raw || 'dark' in raw)) {
    if (themeCode === 'dark') {
      const darkVal = localizeValue(raw.dark, lang);
      if (darkVal) return { value: darkVal, matchedTheme: 'dark' };
    }
    const lightVal = localizeValue(raw.light, lang);
    if (lightVal) return { value: lightVal, matchedTheme: 'light' };
    const fallbackDark = localizeValue(raw.dark, lang);
    if (fallbackDark) return { value: fallbackDark, matchedTheme: 'dark' };
    return { value: '', matchedTheme: 'light' };
  }
  return { value: localizeField(obj, field, lang), matchedTheme: 'light' };
}

function emptyLists() {
  return {
    equipment: [],
    hypothesis_kinds: [],
    parts: [],
    goes_wrong: [],
    faults_from: [],
    hold_back: [],
  };
}

function normalizeText(value) {
  return typeof value === 'string' ? value.trim() : '';
}

function slugify(value) {
  return normalizeText(value)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/**
 * Deterministic 32-bit hash (FNV-1a) for seeding layout positions.
 */
function hashString(input) {
  let h = 0x811c9dc5;
  for (let i = 0; i < input.length; i += 1) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/**
 * Deterministic PRNG (Mulberry32).
 */
function createRng(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Build the complete explorer catalog from raw parsed JSON files.
 *
 * @param {object} raw
 * @param {Array} [raw.cases]
 * @param {Array} [raw.records]
 * @param {Array} [raw.methods]
 * @param {Array} [raw.hypotheses]
 * @param {object} [raw.lists]
 * @param {Array} [raw.rules]
 * @param {object|null} [raw.media]
 * @param {Array|null} [raw.tour]
 */
function buildCatalog(raw = {}) {
  const rawCases = Array.isArray(raw.cases) ? raw.cases : [];
  const rawRecords = Array.isArray(raw.records) ? raw.records : [];
  const rawMethods = Array.isArray(raw.methods) ? raw.methods : [];
  const rawHypotheses = Array.isArray(raw.hypotheses) ? raw.hypotheses : [];
  const rawRules = Array.isArray(raw.rules) ? raw.rules : [];
  const lists = { ...emptyLists(), ...(raw.lists && typeof raw.lists === 'object' ? raw.lists : {}) };
  const media = raw.media && typeof raw.media === 'object' ? raw.media : null;
  const rawTour = Array.isArray(raw.tour) ? raw.tour : null;

  const groupsById = new Map();
  const machinesById = new Map();
  for (const group of lists.equipment || []) {
    const machines = Array.isArray(group.machines) ? group.machines : [];
    const groupEntry = {
      id: group.id,
      title: normalizeText(group.title) || group.id,
      does: normalizeText(group.does),
      machines: machines.map((m) => ({
        id: m.id,
        title: normalizeText(m.title) || m.id,
      })),
    };
    groupsById.set(groupEntry.id, groupEntry);
    for (const machine of groupEntry.machines) {
      machinesById.set(machine.id, {
        ...machine,
        groupId: groupEntry.id,
        groupTitle: groupEntry.title,
      });
    }
  }

  const kindsById = new Map();
  for (const item of lists.hypothesis_kinds || []) {
    kindsById.set(item.id, {
      id: item.id,
      title: normalizeText(item.title) || item.id,
      means: normalizeText(item.means),
      listed: true,
    });
  }

  const partsById = new Map();
  for (const part of lists.parts || []) {
    partsById.set(part.id, {
      id: part.id,
      title: normalizeText(part.title) || part.id,
      machines: Array.isArray(part.machines) ? [...part.machines] : [],
    });
  }

  const goesWrongById = new Map();
  for (const item of lists.goes_wrong || []) {
    goesWrongById.set(item.id, {
      id: item.id,
      title: normalizeText(item.title) || item.id,
      means: normalizeText(item.means),
    });
  }

  const faultsFromById = new Map();
  for (const item of lists.faults_from || []) {
    faultsFromById.set(item.id, {
      id: item.id,
      title: normalizeText(item.title) || item.id,
      means: normalizeText(item.means),
    });
  }

  const holdBackById = new Map();
  for (const item of lists.hold_back || []) {
    holdBackById.set(item.id, {
      id: item.id,
      title: normalizeText(item.title) || item.id,
      means: normalizeText(item.means),
    });
  }

  const recordsByName = new Map();
  for (const rec of rawRecords) {
    recordsByName.set(rec.name, rec);
  }

  const hypothesesByCase = new Map();
  for (const hyp of rawHypotheses) {
    if (!hypothesesByCase.has(hyp.case)) {
      hypothesesByCase.set(hyp.case, []);
    }
    hypothesesByCase.get(hyp.case).push({
      caseId: hyp.case,
      id: hyp.id,
      kind: normalizeText(hyp.kind) || null,
      verdict: normalizeText(hyp.verdict) || 'unknown',
      statement: normalizeText(hyp.statement),
      deciding_text: normalizeText(hyp.deciding_text),
    });
  }

  // Index method metadata and per-case method notes from export/methods.json.
  const methodsById = new Map();
  const methodNotesByPair = new Map();
  for (const method of rawMethods) {
    const uses = Array.isArray(method.cases) ? method.cases : [];
    methodsById.set(method.id, {
      id: method.id,
      title: normalizeText(method.title) || method.id,
      when: normalizeText(method.when),
      questions: Array.isArray(method.questions) ? [...method.questions] : [],
      needs: Array.isArray(method.needs) ? method.needs.map((n) => [...n]) : [],
      cases: uses.map((u) => ({
        id: u.id,
        short: normalizeText(u.short) || u.id,
        note: normalizeText(u.note),
      })),
      listed: true,
    });
    for (const use of uses) {
      const note = normalizeText(use.note);
      if (note) {
        methodNotesByPair.set(`${use.id}::${method.id}`, note);
      }
    }
  }

  // Index rules from export/rules.json.
  const rulesById = new Map();
  const rulesAddedByCase = new Map();
  const rulesExtendedByCase = new Map();
  for (const rule of rawRules) {
    const addedBy = Array.isArray(rule.added_by) ? [...rule.added_by] : [];
    const extendedBy = Array.isArray(rule.extended_by) ? [...rule.extended_by] : [];
    rulesById.set(rule.id, {
      id: rule.id,
      added_by: addedBy,
      extended_by: extendedBy,
    });
    for (const caseId of addedBy) {
      if (!rulesAddedByCase.has(caseId)) rulesAddedByCase.set(caseId, []);
      rulesAddedByCase.get(caseId).push(rule.id);
    }
    for (const caseId of extendedBy) {
      if (!rulesExtendedByCase.has(caseId)) rulesExtendedByCase.set(caseId, []);
      rulesExtendedByCase.get(caseId).push(rule.id);
    }
  }

  // Build graph nodes and edges.
  const nodes = [];
  const nodesById = new Map();
  const casesById = new Map();
  const edges = [];

  const addNode = (node) => {
    nodes.push(node);
    nodesById.set(node.id, node);
    return node;
  };

  for (const rawCase of rawCases) {
    const machineId = normalizeText(rawCase.machine) || null;
    const machineMeta = machineId ? machinesById.get(machineId) : null;
    const groupId = normalizeText(rawCase.group) || (machineMeta ? machineMeta.groupId : null);
    const groupMeta = groupId ? groupsById.get(groupId) : null;
    const caseHyps = hypothesesByCase.get(rawCase.id) || [];
    const caseMethods = Array.isArray(rawCase.methods) ? [...rawCase.methods] : [];
    const caseMethodUses = caseMethods.map((methodId) => {
      const meta = methodsById.get(methodId);
      return {
        methodId,
        title: meta ? meta.title : methodId,
        note: methodNotesByPair.get(`${rawCase.id}::${methodId}`) || '',
      };
    });
    const addedRules = rulesAddedByCase.get(rawCase.id) || [];
    const extendedRules = rulesExtendedByCase.get(rawCase.id) || [];

    const supported = Number(rawCase.supported ?? 0);
    const rejected = Number(rawCase.rejected ?? 0);
    const cannotTell = Number(rawCase.cannot_tell ?? 0);
    const hypothesisCount = Number(rawCase.hypotheses ?? caseHyps.length);

    const caseNode = addNode({
      id: `case:${rawCase.id}`,
      rawId: rawCase.id,
      layer: 'case',
      label: normalizeText(rawCase.short) || rawCase.id,
      title: normalizeText(rawCase.title) || rawCase.id,
      questions: Array.isArray(rawCase.questions) ? [...rawCase.questions] : [],
      machine: machineId,
      machineTitle: machineMeta ? machineMeta.title : (machineId || ''),
      group: groupId,
      groupTitle: groupMeta ? groupMeta.title : (groupId || ''),
      part: normalizeText(rawCase.part),
      parts: Array.isArray(rawCase.parts) ? [...rawCase.parts] : [],
      goes_wrong: Array.isArray(rawCase.goes_wrong) ? [...rawCase.goes_wrong] : [],
      faults_from: Array.isArray(rawCase.faults_from) ? [...rawCase.faults_from] : [],
      hold_back: Array.isArray(rawCase.hold_back) ? [...rawCase.hold_back] : [],
      methods: caseMethods,
      methodUses: caseMethodUses,
      records: Array.isArray(rawCase.records) ? [...rawCase.records] : [],
      hypotheses: caseHyps,
      hypothesisCount,
      verdicts: {
        supported,
        rejected,
        cannot_tell: cannotTell,
        total: hypothesisCount,
      },
      rulesAdded: addedRules,
      rulesExtended: extendedRules,
      degree: 0,
      radius: Math.min(36, Math.max(22, Math.round(20 + Math.sqrt(Math.max(1, hypothesisCount)) * 5.2))),
      data: rawCase,
    });
    casesById.set(rawCase.id, caseNode);

    // Ensure unlisted kinds / methods referenced by exported cases exist in maps.
    for (const hyp of caseHyps) {
      if (hyp.kind && !kindsById.has(hyp.kind)) {
        kindsById.set(hyp.kind, { id: hyp.kind, title: hyp.kind, means: '', listed: false });
      }
    }
    for (const methodId of caseMethods) {
      if (!methodsById.has(methodId)) {
        methodsById.set(methodId, {
          id: methodId,
          title: methodId,
          when: '',
          questions: [],
          needs: [],
          cases: [],
          listed: false,
        });
      }
    }
  }

  // Track hypotheses grouped by kind.
  const hypothesesByKind = new Map();
  for (const caseNode of casesById.values()) {
    for (const hyp of caseNode.hypotheses) {
      if (!hyp.kind) continue;
      if (!hypothesesByKind.has(hyp.kind)) hypothesesByKind.set(hyp.kind, []);
      hypothesesByKind.get(hyp.kind).push(hyp);
    }
  }

  // Hypothesis kind hub nodes (every listed kind + any referenced kind).
  for (const kind of kindsById.values()) {
    const hyps = hypothesesByKind.get(kind.id) || [];
    const caseIds = [...new Set(hyps.map((h) => h.caseId))];
    const verdicts = { supported: 0, rejected: 0, cannot_tell: 0 };
    for (const h of hyps) {
      if (h.verdict in verdicts) verdicts[h.verdict] += 1;
    }
    addNode({
      id: `kind:${kind.id}`,
      rawId: kind.id,
      layer: 'kind',
      label: kind.title,
      title: kind.title,
      means: kind.means,
      listed: kind.listed,
      hypotheses: hyps,
      caseIds,
      verdicts,
      degree: 0,
      radius: Math.min(26, 17 + Math.min(6, caseIds.length * 2)),
    });
  }

  // Method hub nodes (every method in export/methods.json + any referenced).
  for (const method of methodsById.values()) {
    const linkedCaseIds = [];
    const linkedUses = [];
    for (const caseNode of casesById.values()) {
      if (caseNode.methods.includes(method.id)) {
        linkedCaseIds.push(caseNode.rawId);
        linkedUses.push({
          id: caseNode.rawId,
          short: caseNode.label,
          note: methodNotesByPair.get(`${caseNode.rawId}::${method.id}`) || '',
        });
      }
    }
    addNode({
      id: `method:${method.id}`,
      rawId: method.id,
      layer: 'method',
      label: method.id,
      title: method.title,
      when: method.when,
      questions: method.questions,
      needs: method.needs,
      listed: method.listed,
      cases: linkedUses,
      caseIds: linkedCaseIds,
      degree: 0,
      radius: Math.min(26, 17 + Math.min(6, linkedCaseIds.length * 2)),
    });
  }

  // Rule hub nodes (strictly from export/rules.json; IDs only, zero prose).
  for (const rule of rulesById.values()) {
    const validAdded = rule.added_by.filter((cid) => casesById.has(cid));
    const validExtended = rule.extended_by.filter((cid) => casesById.has(cid));
    const caseIds = [...new Set([...validAdded, ...validExtended])];
    addNode({
      id: `rule:${rule.id}`,
      rawId: rule.id,
      layer: 'rule',
      label: rule.id,
      title: rule.id,
      addedBy: validAdded,
      extendedBy: validExtended,
      caseIds,
      degree: 0,
      radius: Math.min(25, 16 + Math.min(6, caseIds.length * 2)),
    });
  }

  // Build edges: Case <-> Hypothesis Kind (one per hypothesis).
  for (const caseNode of casesById.values()) {
    for (const hyp of caseNode.hypotheses) {
      if (!hyp.kind) continue;
      const targetId = `kind:${hyp.kind}`;
      if (!nodesById.has(targetId)) continue;
      edges.push({
        id: `hyp:${caseNode.rawId}:${hyp.id}`,
        kind: 'hypothesis',
        layer: 'kind',
        source: caseNode.id,
        target: targetId,
        caseId: caseNode.rawId,
        kindId: hyp.kind,
        hypothesisId: hyp.id,
        verdict: hyp.verdict,
        statement: hyp.statement,
        deciding_text: hyp.deciding_text,
      });
    }

    // Case <-> Method edges.
    for (const use of caseNode.methodUses) {
      const targetId = `method:${use.methodId}`;
      if (!nodesById.has(targetId)) continue;
      edges.push({
        id: `meth:${caseNode.rawId}:${use.methodId}`,
        kind: 'method',
        layer: 'method',
        source: caseNode.id,
        target: targetId,
        caseId: caseNode.rawId,
        methodId: use.methodId,
        note: use.note,
      });
    }
  }

  // Case <-> Rule edges (added = solid, extended = dashed).
  for (const rule of rulesById.values()) {
    const targetId = `rule:${rule.id}`;
    for (const caseId of rule.added_by) {
      const sourceId = `case:${caseId}`;
      if (!nodesById.has(sourceId)) continue;
      edges.push({
        id: `rule:added:${caseId}:${rule.id}`,
        kind: 'rule',
        layer: 'rule',
        relation: 'added',
        source: sourceId,
        target: targetId,
        caseId,
        ruleId: rule.id,
      });
    }
    for (const caseId of rule.extended_by) {
      const sourceId = `case:${caseId}`;
      if (!nodesById.has(sourceId)) continue;
      edges.push({
        id: `rule:extended:${caseId}:${rule.id}`,
        kind: 'rule',
        layer: 'rule',
        relation: 'extended',
        source: sourceId,
        target: targetId,
        caseId,
        ruleId: rule.id,
      });
    }
  }

  // Assign parallel-edge curve offsets and compute node degrees + adjacency.
  const pairGroups = new Map();
  const adjacency = new Map();
  for (const node of nodes) {
    adjacency.set(node.id, []);
  }
  for (const edge of edges) {
    const key = edge.source < edge.target ? `${edge.source}|${edge.target}` : `${edge.target}|${edge.source}`;
    if (!pairGroups.has(key)) pairGroups.set(key, []);
    pairGroups.get(key).push(edge);
    adjacency.get(edge.source).push(edge);
    adjacency.get(edge.target).push(edge);
    nodesById.get(edge.source).degree += 1;
    nodesById.get(edge.target).degree += 1;
  }
  for (const group of pairGroups.values()) {
    const total = group.length;
    group.forEach((edge, idx) => {
      edge.parallelIndex = idx;
      edge.parallelTotal = total;
    });
  }

  // Build Coverage Matrix: Equipment groups x Q1..Q5.
  const matrixRows = [];
  const makeCells = () => ({ 1: [], 2: [], 3: [], 4: [], 5: [] });

  for (const group of groupsById.values()) {
    const cells = makeCells();
    const caseIds = [];
    for (const caseNode of casesById.values()) {
      if (caseNode.group !== group.id) continue;
      caseIds.push(caseNode.rawId);
      for (const q of caseNode.questions) {
        if (cells[q]) cells[q].push(caseNode.rawId);
      }
    }
    matrixRows.push({
      id: group.id,
      title: group.title,
      does: group.does,
      machines: group.machines,
      cells,
      caseIds,
      ungrouped: false,
    });
  }

  const ungroupedCases = [...casesById.values()].filter((c) => !c.group || !groupsById.has(c.group));
  if (ungroupedCases.length > 0) {
    const cells = makeCells();
    const caseIds = [];
    for (const caseNode of ungroupedCases) {
      caseIds.push(caseNode.rawId);
      for (const q of caseNode.questions) {
        if (cells[q]) cells[q].push(caseNode.rawId);
      }
    }
    matrixRows.push({
      id: UNGROUPED_ID,
      title: 'No group',
      does: 'cases without an equipment group',
      machines: [],
      cells,
      caseIds,
      ungrouped: true,
    });
  }

  const questionTotals = { 1: 0, 2: 0, 3: 0, 4: 0, 5: 0 };
  for (const caseNode of casesById.values()) {
    for (const q of QUESTIONS) {
      if (caseNode.questions.includes(q)) questionTotals[q] += 1;
    }
  }

  const matrix = {
    questions: [...QUESTIONS],
    rows: matrixRows,
    questionTotals,
    populatedCells: matrixRows.reduce(
      (sum, row) => sum + QUESTIONS.filter((q) => row.cells[q].length > 0).length,
      0,
    ),
    totalCells: matrixRows.length * QUESTIONS.length,
  };

  const catalog = {
    lists,
    media,
    rawTour,
    nodes,
    edges,
    nodesById,
    casesById,
    recordsByName,
    groupsById,
    machinesById,
    partsById,
    kindsById,
    goesWrongById,
    faultsFromById,
    holdBackById,
    methodsById,
    rulesById,
    adjacency,
    matrix,
    counts: {
      cases: casesById.size,
      records: recordsByName.size,
      methods: methodsById.size,
      hypotheses: rawHypotheses.length,
      kinds: kindsById.size,
      rules: rulesById.size,
      groups: groupsById.size,
    },
  };

  catalog.tourStops = buildTourStops(catalog, 'en');
  return catalog;
}

/**
 * Return the set of matching `case:<id>` node IDs for the active matrix / peer filter.
 *
 * @param {object} catalog
 * @param {object} filter
 * @param {string|null} [filter.group]
 * @param {number|null} [filter.question]
 * @param {{ type: 'kind'|'method'|'rule', id: string }|null} [filter.peer]
 */
function filterCases(catalog, filter = {}) {
  const { group = null, question = null, peer = null } = filter;
  const peerSet = peer ? new Set(getPeerCases(catalog, peer).map((c) => c.id)) : null;
  const matched = new Set();

  for (const caseNode of catalog.casesById.values()) {
    if (group) {
      if (group === UNGROUPED_ID) {
        if (caseNode.group && catalog.groupsById.has(caseNode.group)) continue;
      } else if (caseNode.group !== group) {
        continue;
      }
    }
    if (question != null && !caseNode.questions.includes(Number(question))) {
      continue;
    }
    if (peerSet && !peerSet.has(caseNode.id)) {
      continue;
    }
    matched.add(caseNode.id);
  }
  return matched;
}

/**
 * Return all exported case nodes that share a hypothesis kind, method, or rule.
 */
function getPeerCases(catalog, peer) {
  if (!peer || !peer.type || !peer.id) return [];
  const results = [];
  for (const caseNode of catalog.casesById.values()) {
    if (peer.type === 'kind') {
      const ok = caseNode.hypotheses.some(
        (h) => h.kind === peer.id && (!peer.verdict || h.verdict === peer.verdict),
      );
      if (ok) results.push(caseNode);
    } else if (peer.type === 'method') {
      if (caseNode.methods.includes(peer.id)) results.push(caseNode);
    } else if (peer.type === 'rule') {
      if (caseNode.rulesAdded.includes(peer.id) || caseNode.rulesExtended.includes(peer.id)) {
        results.push(caseNode);
      }
    }
  }
  return results;
}

/**
 * Return the 1-hop neighborhood of `nodeId` constrained to active layers.
 */
function getNeighborhood(catalog, nodeId, activeLayers = new Set(ALL_LAYERS)) {
  const nodeIds = new Set();
  const edgeIds = new Set();
  if (!nodeId || !catalog.nodesById.has(nodeId)) {
    return { nodeIds, edgeIds };
  }
  nodeIds.add(nodeId);
  const incident = catalog.adjacency.get(nodeId) || [];
  for (const edge of incident) {
    if (!activeLayers.has(edge.layer)) continue;
    const otherId = edge.source === nodeId ? edge.target : edge.source;
    const other = catalog.nodesById.get(otherId);
    if (!other || !activeLayers.has(other.layer)) continue;
    edgeIds.add(edge.id);
    nodeIds.add(otherId);
  }
  return { nodeIds, edgeIds };
}

/**
 * Instant multi-token search across cases, hypotheses, hypothesis kinds, methods, and rules.
 */
function searchCatalog(catalog, query) {
  const cleaned = normalizeText(query).toLowerCase();
  if (!cleaned) return [];
  const tokens = cleaned.split(/\s+/).filter(Boolean);
  const matchesAll = (haystack) => tokens.every((tok) => haystack.includes(tok));

  const hits = [];

  for (const caseNode of catalog.casesById.values()) {
    const partTitles = caseNode.parts.map((pid) => catalog.partsById.get(pid)?.title || pid);
    const goesWrongTitles = caseNode.goes_wrong.map((gid) => catalog.goesWrongById.get(gid)?.title || gid);
    const baseText = [
      caseNode.rawId,
      caseNode.label,
      caseNode.title,
      caseNode.machine || '',
      caseNode.machineTitle,
      caseNode.group || '',
      caseNode.groupTitle,
      caseNode.part,
      ...caseNode.parts,
      ...partTitles,
      ...caseNode.goes_wrong,
      ...goesWrongTitles,
      ...caseNode.records,
    ]
      .join(' ')
      .toLowerCase();

    if (matchesAll(baseText)) {
      hits.push({
        nodeId: caseNode.id,
        layer: 'case',
        title: caseNode.label,
        subtitle: caseNode.title,
        matchContext: [caseNode.machineTitle || caseNode.machine, caseNode.part].filter(Boolean).join(' · '),
        score: caseNode.label.toLowerCase().includes(cleaned) || caseNode.rawId.toLowerCase().includes(cleaned) ? 100 : 80,
      });
    } else {
      // Check case's hypotheses (statement, deciding_text, kind).
      const hypHit = caseNode.hypotheses.find((h) => {
        const kindMeta = h.kind ? catalog.kindsById.get(h.kind) : null;
        const hypText = [h.id, h.kind || '', kindMeta?.title || '', h.verdict, h.statement, h.deciding_text]
          .join(' ')
          .toLowerCase();
        return matchesAll(hypText);
      });
      if (hypHit) {
        hits.push({
          nodeId: caseNode.id,
          layer: 'case',
          title: caseNode.label,
          subtitle: `${hypHit.id} (${hypHit.verdict.replace('_', ' ')}): ${hypHit.statement}`,
          matchContext: hypHit.deciding_text || hypHit.kind || 'hypothesis',
          score: 72,
        });
      }
    }
  }

  for (const node of catalog.nodes) {
    if (node.layer === 'kind') {
      const hay = [node.rawId, node.title, node.means].join(' ').toLowerCase();
      if (matchesAll(hay)) {
        hits.push({
          nodeId: node.id,
          layer: 'kind',
          title: node.title,
          subtitle: node.means || node.rawId,
          matchContext: `${node.hypotheses.length} hypotheses`,
          score: node.rawId.toLowerCase() === cleaned ? 95 : 70,
        });
      }
    } else if (node.layer === 'method') {
      const notes = node.cases.map((c) => `${c.short} ${c.note}`).join(' ');
      const hay = [node.rawId, node.title, node.when, notes].join(' ').toLowerCase();
      if (matchesAll(hay)) {
        const noteHit = node.cases.find((c) => c.note && matchesAll(c.note.toLowerCase()));
        hits.push({
          nodeId: node.id,
          layer: 'method',
          title: node.rawId,
          subtitle: noteHit ? `${noteHit.short}: ${noteHit.note}` : node.title,
          matchContext: `${node.caseIds.length} ${node.caseIds.length === 1 ? 'case' : 'cases'}`,
          score: node.rawId.toLowerCase().includes(cleaned) ? 90 : 68,
        });
      }
    } else if (node.layer === 'rule') {
      const hay = node.rawId.toLowerCase();
      if (matchesAll(hay)) {
        hits.push({
          nodeId: node.id,
          layer: 'rule',
          title: node.rawId,
          subtitle: `${node.addedBy.length} added · ${node.extendedBy.length} extended`,
          matchContext: 'rule id',
          score: 85,
        });
      }
    }
  }

  hits.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));
  return hits;
}

function normalizeMediaEntry(entry, matchedBy, matchedKey, lang = 'en', theme = 'light') {
  if (!entry || typeof entry !== 'object') return null;
  const srcRes = localizeThemedField(entry, 'src', lang, theme);
  if (!srcRes.value) return null;
  const fallbackRes = localizeThemedField(entry, 'fallback', lang, theme);
  return {
    src: srcRes.value,
    alt: localizeField(entry, 'alt', lang) || `${matchedBy}: ${matchedKey}`,
    caption: localizeField(entry, 'caption', lang),
    fallback: fallbackRes.value || null,
    themeMatched: srcRes.matchedTheme,
    matchedBy,
    matchedKey,
  };
}

/**
 * Resolve linked media (GIF / figure) using strict precedence:
 *   case -> part (checks `parts[]`, then `part` and its slug) -> machine -> group
 */
function resolveMedia(catalog, target, lang = 'en', theme = 'light') {
  const manifest = catalog.media;
  if (!manifest || typeof manifest !== 'object' || !target) return null;

  const casesMap = manifest.cases && typeof manifest.cases === 'object' ? manifest.cases : {};
  const partsMap = manifest.parts && typeof manifest.parts === 'object' ? manifest.parts : {};
  const machinesMap = manifest.machines && typeof manifest.machines === 'object' ? manifest.machines : {};
  const groupsMap = manifest.groups && typeof manifest.groups === 'object' ? manifest.groups : {};

  if (target.layer === 'case') {
    if (casesMap[target.rawId]) {
      const found = normalizeMediaEntry(casesMap[target.rawId], 'case', target.rawId, lang, theme);
      if (found) return found;
    }

    const partCandidates = [];
    for (const partId of target.parts || []) {
      partCandidates.push(partId);
    }
    if (target.part) {
      partCandidates.push(target.part);
      const slug = slugify(target.part);
      if (slug && slug !== target.part) partCandidates.push(slug);
    }
    for (const key of partCandidates) {
      if (partsMap[key]) {
        const found = normalizeMediaEntry(partsMap[key], 'part', key, lang, theme);
        if (found) return found;
      }
    }

    if (target.machine && machinesMap[target.machine]) {
      const found = normalizeMediaEntry(machinesMap[target.machine], 'machine', target.machine, lang, theme);
      if (found) return found;
    }

    if (target.group && groupsMap[target.group]) {
      const found = normalizeMediaEntry(groupsMap[target.group], 'group', target.group, lang, theme);
      if (found) return found;
    }
    return null;
  }

  if (target.group && groupsMap[target.group]) {
    return normalizeMediaEntry(groupsMap[target.group], 'group', target.group, lang, theme);
  }
  if (target.machine && machinesMap[target.machine]) {
    return normalizeMediaEntry(machinesMap[target.machine], 'machine', target.machine, lang, theme);
  }
  if (target.part && partsMap[target.part]) {
    return normalizeMediaEntry(partsMap[target.part], 'part', target.part, lang, theme);
  }
  return null;
}

/**
 * Build tour stops from optional `tour.json` or derive sensible default stops
 * directly from the loaded catalog.
 */
function buildTourStops(catalog, lang = 'en') {
  const code = normalizeLang(lang);
  if (Array.isArray(catalog.rawTour) && catalog.rawTour.length > 0) {
    return catalog.rawTour
      .filter((stop) => stop && typeof stop === 'object' && localizeField(stop, 'title', code))
      .map((stop) => ({
        title: localizeField(stop, 'title', code),
        caption: localizeField(stop, 'caption', code),
        select: normalizeText(stop.select) || null,
        filter: stop.filter && typeof stop.filter === 'object' ? { ...stop.filter } : null,
        layers: Array.isArray(stop.layers) ? stop.layers.filter((l) => ALL_LAYERS.includes(l)) : [...ALL_LAYERS],
      }));
  }

  const stops = [];
  const { counts, matrix } = catalog;
  const coveredGroups = matrix.rows.filter((r) => r.caseIds.length > 0).length;
  const gapGroups = matrix.rows.filter((r) => r.caseIds.length === 0).length;

  stops.push({
    title: code === 'ko' ? '공개 카탈로그 개요' : 'Publishable catalog overview',
    caption:
      code === 'ko'
        ? `사례 ${counts.cases}건, 가설 ${counts.hypotheses}건, 분석 기법 ${counts.methods}종, 규칙 ${counts.rules}개가 설비 그룹 ${coveredGroups}개에 걸쳐 연결되어 있습니다${gapGroups > 0 ? ` (미충원 그룹 ${gapGroups}개)` : ''}.`
        : `${counts.cases} exported ${counts.cases === 1 ? 'case' : 'cases'}, ${counts.hypotheses} ${counts.hypotheses === 1 ? 'hypothesis' : 'hypotheses'}, ${counts.methods} ${counts.methods === 1 ? 'method' : 'methods'}, and ${counts.rules} ${counts.rules === 1 ? 'rule' : 'rules'} across ${coveredGroups} covered equipment ${coveredGroups === 1 ? 'group' : 'groups'}${gapGroups > 0 ? ` (${gapGroups} still open)` : ''}.`,
    select: null,
    filter: null,
    layers: [...ALL_LAYERS],
  });

  const populatedRow = matrix.rows.find((r) => r.caseIds.length > 0);
  if (populatedRow) {
    stops.push({
      title: code === 'ko' ? `커버리지 초점: ${populatedRow.title}` : `Coverage focus: ${populatedRow.title}`,
      caption:
        code === 'ko'
          ? `${populatedRow.title}${populatedRow.does ? ` (${populatedRow.does})` : ''} 필터를 적용하면 해당 사례 ${populatedRow.caseIds.length}건이 강조되고, 빈 셀은 아직 다루지 않은 질문 공백을 보여줍니다.`
          : `Filtering by ${populatedRow.title}${populatedRow.does ? ` (${populatedRow.does})` : ''} highlights its ${populatedRow.caseIds.length} ${populatedRow.caseIds.length === 1 ? 'case' : 'cases'} while empty cells show remaining question gaps.`,
      select: null,
      filter: { group: populatedRow.id, question: null },
      layers: ['case', 'kind', 'method'],
    });
  }

  const richestCase = [...catalog.casesById.values()].sort(
    (a, b) => b.hypothesisCount - a.hypothesisCount || a.rawId.localeCompare(b.rawId),
  )[0];
  if (richestCase) {
    stops.push({
      title: code === 'ko' ? `사례 연결망: ${richestCase.label}` : `Case neighborhood: ${richestCase.label}`,
      caption:
        code === 'ko'
          ? '사례를 선택하면 1-홉 가설 유형, 분석 기법, 규칙이 강조됩니다. 우측 상세 패널에서 유형·기법·규칙 배지를 클릭하면 공유 사례를 한눈에 비교할 수 있습니다.'
          : `Selecting a case highlights its 1-hop hypothesis kinds, methods, and rules. Click any kind, method, or rule pill in the inspector to highlight peer cases.`,
      select: richestCase.id,
      filter: null,
      layers: [...ALL_LAYERS],
    });
  }

  const sharedHub = catalog.nodes
    .filter((n) => (n.layer === 'kind' || n.layer === 'method') && n.caseIds.length >= 2)
    .sort((a, b) => b.caseIds.length - a.caseIds.length || a.id.localeCompare(b.id))[0];
  if (sharedHub) {
    const kindLabelKo = sharedHub.layer === 'kind' ? '가설 유형' : '분석 기법';
    const kindLabelEn = sharedHub.layer === 'kind' ? 'hypothesis kind' : 'method';
    stops.push({
      title: code === 'ko' ? `공유 ${kindLabelKo}: ${sharedHub.label}` : `Shared ${kindLabelEn}: ${sharedHub.label}`,
      caption:
        code === 'ko'
          ? `이 허브는 내보낸 사례 ${sharedHub.caseIds.length}건을 연결해 판정과 기법 메모를 나란히 비교할 수 있게 합니다.`
          : `This hub connects ${sharedHub.caseIds.length} exported cases, letting you compare verdicts and method notes side by side.`,
      select: sharedHub.id,
      filter: null,
      layers: [...ALL_LAYERS],
    });
  }

  const firstRule = catalog.nodes.find((n) => n.layer === 'rule');
  if (firstRule) {
    stops.push({
      title: code === 'ko' ? `규칙 계보: ${firstRule.label}` : `Rule lineage: ${firstRule.label}`,
      caption:
        code === 'ko'
          ? '보라색 실선은 규칙을 추가한 사례, 점선은 규칙을 확장한 사례를 뜻합니다. 공개 내보내기에는 사례 ID와 규칙 ID만 포함됩니다.'
          : `Solid plum edges mark cases that added a rule; dashed plum edges mark cases that extended it. Only exported case IDs and rule IDs appear here.`,
      select: firstRule.id,
      filter: null,
      layers: ['case', 'rule'],
    });
  }

  return stops;
}

/**
 * Compute deterministic seeded force-directed coordinates for all graph nodes.
 * Never mutates input nodes; returns a Map<nodeId, { x, y }>.
 */
function computeForceLayout(nodes, edges, options = {}) {
  const nCount = Math.max(1, nodes.length);
  const scaleFactor = nCount > 24 ? Math.sqrt(nCount / 11) : 1;
  const width = Math.round(Math.max(options.width || 860, (options.width || 860) * scaleFactor * 1.35));
  const height = Math.round(Math.max(options.height || 660, (options.height || 660) * scaleFactor));
  const iterations = options.iterations || 260;
  const cx = width / 2;
  const cy = height / 2;

  const positions = new Map();
  if (nodes.length === 0) return positions;

  const seedInput = nodes.map((n) => n.id).sort().join('|');
  const rand = createRng(hashString(seedInput || 'ea-explorer'));

  // Group nodes by layer for clean initial ring placement.
  const byLayer = { case: [], kind: [], method: [], rule: [] };
  for (const node of nodes) {
    (byLayer[node.layer] || byLayer.case).push(node);
  }

  const state = [];
  const byId = new Map();

  const placeArc = (list, rx, ry, startAngle, spanAngle) => {
    const count = list.length;
    list.forEach((node, idx) => {
      const frac = count === 1 ? 0.5 : idx / count;
      const angle = startAngle + frac * spanAngle + (rand() - 0.5) * 0.14;
      const jitter = (rand() - 0.5) * 14;
      const item = {
        id: node.id,
        layer: node.layer,
        radius: node.radius || 20,
        degree: node.degree || 0,
        x: cx + Math.cos(angle) * (rx + jitter),
        y: cy + Math.sin(angle) * (ry + jitter),
        vx: 0,
        vy: 0,
      };
      state.push(item);
      byId.set(node.id, item);
    });
  };

  placeArc(byLayer.case, Math.min(width, height) * 0.14, Math.min(width, height) * 0.12, -Math.PI * 0.5, Math.PI * 2);
  placeArc(byLayer.kind, width * 0.28, height * 0.26, -Math.PI * 0.92, Math.PI * 0.78);
  placeArc(byLayer.method, width * 0.30, height * 0.28, Math.PI * 0.16, Math.PI * 0.72);
  placeArc(byLayer.rule, width * 0.29, height * 0.25, -Math.PI * 0.12, Math.PI * 0.36);

  // Deduplicate node pairs for spring forces so multi-hypothesis links don't over-pull.
  const uniqueLinks = [];
  const seenPairs = new Set();
  for (const edge of edges) {
    const key = edge.source < edge.target ? `${edge.source}|${edge.target}` : `${edge.target}|${edge.source}`;
    if (seenPairs.has(key)) continue;
    seenPairs.add(key);
    const a = byId.get(edge.source);
    const b = byId.get(edge.target);
    if (a && b) uniqueLinks.push({ a, b, layer: edge.layer });
  }

  const targetDist = {
    kind: Math.round(185 * Math.max(1, scaleFactor * 0.96)),
    method: Math.round(205 * Math.max(1, scaleFactor * 0.96)),
    rule: Math.round(195 * Math.max(1, scaleFactor * 0.96)),
  };
  const paddingX = 96;
  const paddingY = 72;

  for (let iter = 0; iter < iterations; iter += 1) {
    const cooling = 1 - iter / (iterations + 40);

    // Pairwise repulsion + collision guard.
    for (let i = 0; i < state.length; i += 1) {
      const a = state[i];
      for (let j = i + 1; j < state.length; j += 1) {
        const b = state[j];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let distSq = dx * dx + dy * dy;
        if (distSq < 1) {
          dx = (rand() - 0.5) * 2;
          dy = (rand() - 0.5) * 2;
          distSq = dx * dx + dy * dy + 0.01;
        }
        const dist = Math.sqrt(distSq);
        const minSep = a.radius + b.radius + (nodes.length > 24 ? 114 : 64);
        const repulse = (nodes.length > 24 ? 26000 : 12500) / distSq;
        const push = dist < minSep ? repulse + (minSep - dist) * 0.28 : repulse;
        const fx = (dx / dist) * push;
        const fy = (dy / dist) * push;
        a.vx -= fx;
        a.vy -= fy;
        b.vx += fx;
        b.vy += fy;
      }
    }

    // Spring attraction along unique links.
    for (const link of uniqueLinks) {
      const dx = link.b.x - link.a.x;
      const dy = link.b.y - link.a.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 1;
      const ideal = targetDist[link.layer] || 160;
      const force = (dist - ideal) * 0.048;
      const fx = (dx / dist) * force;
      const fy = (dy / dist) * force;
      link.a.vx += fx;
      link.a.vy += fy;
      link.b.vx -= fx;
      link.b.vy -= fy;
    }

    // Center gravity (stronger for cases, gentle outer anchor for 0-degree catalog items).
    for (const item of state) {
      const pull = item.layer === 'case' ? 0.026 : item.degree === 0 ? 0.012 : 0.014;
      let targetX = cx;
      let targetY = cy;
      if (item.degree === 0) {
        // Keep unused catalog entries neatly in the lower-left / outer margin without drifting away.
        targetX = cx + width * 0.28;
        targetY = cy + height * 0.28;
      }
      item.vx += (targetX - item.x) * pull;
      item.vy += (targetY - item.y) * pull;
    }

    // Integrate with damping and gentle bounds.
    const maxStep = 18 * cooling + 1.5;
    for (const item of state) {
      item.vx *= 0.82;
      item.vy *= 0.82;
      const speed = Math.sqrt(item.vx * item.vx + item.vy * item.vy);
      if (speed > maxStep) {
        item.vx = (item.vx / speed) * maxStep;
        item.vy = (item.vy / speed) * maxStep;
      }
      item.x = Math.min(width - paddingX, Math.max(paddingX, item.x + item.vx));
      item.y = Math.min(height - paddingY, Math.max(paddingY, item.y + item.vy));
    }
  }

  for (const item of state) {
    positions.set(item.id, {
      x: Math.round(item.x * 10) / 10,
      y: Math.round(item.y * 10) / 10,
    });
  }
  return positions;
}

const api = {
  QUESTIONS,
  UNGROUPED_ID,
  ALL_LAYERS,
  REQUIRED_FILES,
  OPTIONAL_FILES,
  SUPPORTED_LANGS,
  SUPPORTED_THEMES,
  normalizeLang,
  normalizeTheme,
  localizeValue,
  buildCatalog,
  filterCases,
  getPeerCases,
  getNeighborhood,
  searchCatalog,
  resolveMedia,
  buildTourStops,
  computeForceLayout,
};

if (typeof module !== 'undefined' && module.exports) {
  module.exports = api;
}
globalScope.__EA_EXPLORER_MODEL__ = api;
})(typeof globalThis !== 'undefined' ? globalThis : window);
