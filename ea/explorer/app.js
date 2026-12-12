(() => {
  'use strict';

  const {
    ALL_LAYERS,
    OPTIONAL_FILES,
    QUESTIONS,
    REQUIRED_FILES,
    UNGROUPED_ID,
    buildCatalog,
    computeForceLayout,
    filterCases,
    getNeighborhood,
    getPeerCases,
    resolveMedia,
    searchCatalog,
  } = globalThis.__EA_EXPLORER_MODEL__;

const SVG_NS = 'http://www.w3.org/2000/svg';

const COLORS = {
  paper: '#f3eddf',
  card: '#fcfbf7',
  border: '#d6d2c6',
  ink: '#1b1916',
  muted: '#7d7871',
  supported: '#23438e',
  rejected: '#c4181f',
  cannot_tell: '#956003',
  unknown: '#7d7871',
  kind: '#6a563d',
  kindSoft: '#f1ece2',
  method: '#27757d',
  methodSoft: '#e4f1f2',
  rule: '#7a4fa0',
  ruleSoft: '#f1eaf7',
};

const LAYER_META = [
  { id: 'case', label: 'Cases', color: COLORS.supported },
  { id: 'kind', label: 'Hypothesis kinds', color: COLORS.kind },
  { id: 'method', label: 'Methods', color: COLORS.method },
  { id: 'rule', label: 'Rules', color: COLORS.rule },
];

const state = {
  catalog: null,
  positions: new Map(),
  activeLayers: new Set(ALL_LAYERS),
  selectedId: null,
  filter: {
    group: null,
    question: null,
    peer: null, // { type: 'kind'|'method'|'rule', id: string, label: string }
  },
  tourActive: false,
  tourIndex: 0,
  searchHits: [],
  searchActiveIndex: -1,
  view: { tx: 0, ty: 0, scale: 1 },
  drag: null, // { kind: 'pan'|'node', ... }
  assetBaseUrl: null,
  localObjectUrls: new Map(),
};

const dom = {
  summary: document.getElementById('catalog-summary'),
  searchInput: document.getElementById('search-input'),
  searchClear: document.getElementById('search-clear'),
  searchResults: document.getElementById('search-results'),
  tourToggleBtn: document.getElementById('tour-toggle-btn'),
  folderInput: document.getElementById('folder-input'),
  overlayFolderInput: document.getElementById('overlay-folder-input'),
  resetAllBtn: document.getElementById('reset-all-btn'),
  matrixMeta: document.getElementById('matrix-meta'),
  matrixContainer: document.getElementById('matrix-container'),
  matrixFoot: document.getElementById('matrix-foot'),
  filterCard: document.getElementById('filter-card'),
  filterStrip: document.getElementById('filter-strip'),
  filterResetBtn: document.getElementById('filter-reset-btn'),
  layerBar: document.getElementById('layer-bar'),
  svg: document.getElementById('graph-svg'),
  viewport: document.getElementById('graph-viewport'),
  edgesGroup: document.getElementById('graph-edges'),
  nodesGroup: document.getElementById('graph-nodes'),
  edgeTooltip: document.getElementById('edge-tooltip'),
  stageControls: document.getElementById('stage-controls'),
  zoomInBtn: document.getElementById('zoom-in-btn'),
  zoomOutBtn: document.getElementById('zoom-out-btn'),
  zoomFitBtn: document.getElementById('zoom-fit-btn'),
  relayoutBtn: document.getElementById('relayout-btn'),
  tourBar: document.getElementById('tour-bar'),
  tourKicker: document.getElementById('tour-kicker'),
  tourTitle: document.getElementById('tour-title'),
  tourCaption: document.getElementById('tour-caption'),
  tourPrevBtn: document.getElementById('tour-prev-btn'),
  tourNextBtn: document.getElementById('tour-next-btn'),
  tourExitBtn: document.getElementById('tour-exit-btn'),
  loadOverlay: document.getElementById('load-overlay'),
  loadMessage: document.getElementById('load-message'),
  inspector: document.getElementById('inspector'),
  lightbox: document.getElementById('lightbox'),
  lightboxImg: document.getElementById('lightbox-img'),
  lightboxCaption: document.getElementById('lightbox-caption'),
  lightboxClose: document.getElementById('lightbox-close'),
};

function el(tag, attrs = {}, children = []) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === null || v === undefined || v === false) continue;
    if (k === 'className') node.className = v;
    else if (k === 'textContent') node.textContent = v;
    else if (k.startsWith('on') && typeof v === 'function') node.addEventListener(k.slice(2).toLowerCase(), v);
    else if (k === 'dataset' && typeof v === 'object') {
      for (const [dk, dv] of Object.entries(v)) node.dataset[dk] = dv;
    } else node.setAttribute(k, v === true ? '' : String(v));
  }
  for (const child of Array.isArray(children) ? children : [children]) {
    if (child === null || child === undefined || child === false) continue;
    node.appendChild(typeof child === 'string' ? document.createTextNode(child) : child);
  }
  return node;
}

function svgEl(tag, attrs = {}) {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v !== null && v !== undefined) node.setAttribute(k, String(v));
  }
  return node;
}

function formatVerdict(verdict) {
  if (verdict === 'cannot_tell') return 'cannot tell';
  return verdict || 'unknown';
}

function verdictColor(verdict) {
  return COLORS[verdict] || COLORS.unknown;
}

function clearLocalObjectUrls() {
  for (const url of state.localObjectUrls.values()) {
    URL.revokeObjectURL(url);
  }
  state.localObjectUrls.clear();
}

function resolveAssetUrl(src) {
  if (!src) return '';
  if (/^(data:|https?:|blob:|\/)/i.test(src)) return src;
  const cleaned = src.replace(/^\.\//, '');
  if (state.localObjectUrls.has(cleaned)) return state.localObjectUrls.get(cleaned);
  const baseName = cleaned.split('/').pop();
  if (baseName && state.localObjectUrls.has(baseName)) return state.localObjectUrls.get(baseName);
  if (state.assetBaseUrl) {
    try {
      return new URL(src, state.assetBaseUrl).href;
    } catch {
      return src;
    }
  }
  return src;
}

function hasActiveFilters() {
  return Boolean(state.filter.group || state.filter.question != null || state.filter.peer);
}

function resetAllState({ keepTour = false } = {}) {
  state.selectedId = null;
  state.filter = { group: null, question: null, peer: null };
  state.activeLayers = new Set(ALL_LAYERS);
  if (!keepTour) state.tourActive = false;
  dom.searchInput.value = '';
  dom.searchClear.hidden = true;
  closeSearchResults();
  renderAll();
  fitGraphToView();
}

function loadRawData(raw, assetBaseUrl = null) {
  state.assetBaseUrl = assetBaseUrl;
  state.catalog = buildCatalog(raw);
  state.selectedId = null;
  state.filter = { group: null, question: null, peer: null };
  state.activeLayers = new Set(ALL_LAYERS);
  state.tourActive = false;
  state.tourIndex = 0;

  const rect = dom.svg.getBoundingClientRect();
  state.positions = computeForceLayout(state.catalog.nodes, state.catalog.edges, {
    width: Math.max(760, rect.width || 860),
    height: Math.max(580, rect.height || 660),
  });

  dom.loadOverlay.hidden = true;
  renderAll();
  fitGraphToView();
}

async function fetchJsonStrict(url) {
  const res = await fetch(url, { cache: 'no-store' });
  if (!res.ok) {
    throw new Error(`${url} (${res.status})`);
  }
  return res.json();
}

async function fetchJsonOptional(urls) {
  for (const url of urls) {
    try {
      const res = await fetch(url, { cache: 'no-store' });
      if (res.ok) {
        return { data: await res.json(), url: new URL(url, window.location.href).href };
      }
    } catch {
      // Optional manifest absent or unreadable; continue silently.
    }
  }
  return { data: null, url: null };
}

async function bootstrapData() {
  if (window.__EA_EXPLORER_DATA__ && typeof window.__EA_EXPLORER_DATA__ === 'object') {
    loadRawData(window.__EA_EXPLORER_DATA__, window.location.href);
    return;
  }

  if (window.location.protocol === 'file:') {
    dom.summary.textContent = 'Select exported folder to load';
    dom.loadOverlay.hidden = false;
    dom.loadMessage.textContent =
      'Opened directly from disk (file://). Pick your export/ folder below to load the six JSON files client-side with no server.';
    renderEmptyInspector();
    return;
  }

  const params = new URLSearchParams(window.location.search);
  const rawBase = params.get('data') || './export';
  const base = rawBase.replace(/\/+$/, '');
  const baseWithSlash = `${base}/`;

  try {
    const [cases, records, methods, hypotheses, lists, rules] = await Promise.all(
      REQUIRED_FILES.map((file) => fetchJsonStrict(`${baseWithSlash}${file}`)),
    );

    const [mediaRes, tourRes] = await Promise.all([
      fetchJsonOptional([`${baseWithSlash}media.json`]),
      fetchJsonOptional([`${baseWithSlash}tour.json`]),
    ]);

    const assetBase = mediaRes.url || new URL(baseWithSlash, window.location.href).href;
    loadRawData(
      {
        cases,
        records,
        methods,
        hypotheses,
        lists,
        rules,
        media: mediaRes.data,
        tour: tourRes.data,
      },
      assetBase,
    );
  } catch (err) {
    dom.summary.textContent = 'No catalog loaded';
    dom.loadOverlay.hidden = false;
    dom.loadMessage.textContent =
      window.location.protocol === 'file:'
        ? 'Opened directly from disk (file://). Pick your export/ folder below to load the six JSON files client-side with no server.'
        : `Could not load export files from "${base}" (${err.message}). Serve an export directory or pick a local export/ folder below.`;
    renderEmptyInspector();
  }
}

async function handleFolderSelection(fileList) {
  const files = Array.from(fileList || []);
  if (files.length === 0) return;

  clearLocalObjectUrls();
  const byName = new Map();
  for (const file of files) {
    const rel = (file.webkitRelativePath || file.name).replace(/\\/g, '/');
    const name = file.name;
    // Prefer files inside an `export/` directory if the user picked the repository root.
    if (!byName.has(name) || rel.includes('/export/')) {
      byName.set(name, file);
    }
    if (!name.endsWith('.json')) {
      const url = URL.createObjectURL(file);
      state.localObjectUrls.set(name, url);
      const parts = rel.split('/');
      if (parts.length > 1) {
        state.localObjectUrls.set(parts.slice(1).join('/'), url);
      }
      state.localObjectUrls.set(rel, url);
    }
  }

  const missing = REQUIRED_FILES.filter((name) => !byName.has(name));
  if (missing.length > 0) {
    dom.loadOverlay.hidden = false;
    dom.loadMessage.textContent = `Selected folder is missing required export files: ${missing.join(', ')}. Run "ea export" first.`;
    return;
  }

  try {
    const parsed = {};
    for (const name of [...REQUIRED_FILES, ...OPTIONAL_FILES]) {
      const file = byName.get(name);
      if (!file) continue;
      const key = name.replace(/\.json$/, '');
      parsed[key] = JSON.parse(await file.text());
    }
    loadRawData(parsed, null);
  } catch (err) {
    dom.loadOverlay.hidden = false;
    dom.loadMessage.textContent = `Could not parse JSON in selected folder: ${err.message}`;
  }
}

/* ---------- Rendering ---------- */

function renderAll() {
  if (!state.catalog) return;
  renderTopSummary();
  renderLayerBar();
  renderCoverageMatrix();
  renderFilterCard();
  renderGraph();
  renderInspector();
  renderTourBar();
}

function renderTopSummary() {
  const { counts } = state.catalog;
  const parts = [
    `${counts.cases} ${counts.cases === 1 ? 'case' : 'cases'}`,
    `${counts.hypotheses} ${counts.hypotheses === 1 ? 'hypothesis' : 'hypotheses'}`,
    `${counts.methods} ${counts.methods === 1 ? 'method' : 'methods'}`,
    `${counts.rules} ${counts.rules === 1 ? 'rule' : 'rules'}`,
  ];
  dom.summary.textContent = parts.join(' · ');
  dom.resetAllBtn.hidden = !(state.selectedId || hasActiveFilters() || state.activeLayers.size !== ALL_LAYERS.length);
  dom.tourToggleBtn.classList.toggle('is-active', state.tourActive);
}

function renderLayerBar() {
  const { nodes } = state.catalog;
  dom.layerBar.innerHTML = '';
  for (const meta of LAYER_META) {
    const count = nodes.filter((n) => n.layer === meta.id).length;
    const isOn = state.activeLayers.has(meta.id);
    const btn = el(
      'button',
      {
        type: 'button',
        className: `layer-pill${isOn ? '' : ' is-off'}`,
        'aria-pressed': String(isOn),
        dataset: { layer: meta.id },
        onClick: () => toggleLayer(meta.id),
      },
      [
        el('span', { className: 'layer-dot', style: `background:${meta.color}` }),
        el('span', { textContent: meta.label }),
        el('span', { className: 'layer-count', textContent: String(count) }),
      ],
    );
    dom.layerBar.appendChild(btn);
  }
}

function toggleLayer(layerId) {
  if (state.activeLayers.has(layerId)) {
    if (state.activeLayers.size === 1) return; // keep at least one layer active
    state.activeLayers.delete(layerId);
    if (state.selectedId) {
      const sel = state.catalog.nodesById.get(state.selectedId);
      if (sel && sel.layer === layerId) state.selectedId = null;
    }
  } else {
    state.activeLayers.add(layerId);
  }
  renderAll();
}

function renderCoverageMatrix() {
  const { matrix } = state.catalog;
  const selectedNode = state.selectedId ? state.catalog.nodesById.get(state.selectedId) : null;
  const selectedCase = selectedNode && selectedNode.layer === 'case' ? selectedNode : null;
  const selectedCaseGroup = selectedCase
    ? selectedCase.group && state.catalog.groupsById.has(selectedCase.group)
      ? selectedCase.group
      : UNGROUPED_ID
    : null;

  dom.matrixMeta.textContent = `${matrix.populatedCells} / ${matrix.totalCells} cells`;
  dom.matrixContainer.innerHTML = '';

  if (matrix.rows.length === 0) {
    dom.matrixContainer.appendChild(
      el('p', {
        className: 'panel-meta',
        textContent: 'No equipment groups listed in export/lists.json.',
      }),
    );
    dom.matrixFoot.textContent = '';
    return;
  }

  const table = el('table', { className: 'matrix-table' });
  const thead = el('thead');
  const headRow = el('tr', {}, [
    el('th', { scope: 'col' }),
    ...QUESTIONS.map((q) => {
      const active = state.filter.question === q;
      const caseMatch = selectedCase ? selectedCase.questions.includes(q) : false;
      return el(
        'th',
        { scope: 'col' },
        el('button', {
          type: 'button',
          className: `matrix-q-btn${active ? ' is-active' : ''}${caseMatch ? ' is-case-match' : ''}`,
          textContent: `Q${q}`,
          title: `Filter by Question ${q} (${matrix.questionTotals[q]} cases)`,
          dataset: { question: String(q) },
          onClick: () => toggleQuestionFilter(q),
        }),
      );
    }),
  ]);
  thead.appendChild(headRow);
  table.appendChild(thead);

  const tbody = el('tbody');
  for (const row of matrix.rows) {
    const groupActive = state.filter.group === row.id && state.filter.question == null;
    const groupMatch = selectedCaseGroup === row.id;
    const machinesLabel = row.machines.map((m) => m.title).join(', ');

    const tr = el('tr', {}, [
      el(
        'th',
        { scope: 'row' },
        el(
          'button',
          {
            type: 'button',
            className: `matrix-group-btn${groupActive ? ' is-active' : ''}${groupMatch ? ' is-case-match' : ''}`,
            dataset: { group: row.id },
            title: row.does ? `${row.title}: ${row.does}` : row.title,
            onClick: () => toggleGroupFilter(row.id),
          },
          [
            el('span', { className: 'matrix-group-name', textContent: row.title }),
            row.does ? el('span', { className: 'matrix-group-does', textContent: row.does }) : null,
            machinesLabel ? el('span', { className: 'matrix-group-machines', textContent: machinesLabel }) : null,
          ],
        ),
      ),
      ...QUESTIONS.map((q) => {
        const count = row.cells[q].length;
        const cellActive = state.filter.group === row.id && state.filter.question === q;
        const cellMatch = selectedCase && selectedCaseGroup === row.id && selectedCase.questions.includes(q);
        return el(
          'td',
          {},
          el('button', {
            type: 'button',
            className: `matrix-cell-btn ${count > 0 ? 'is-populated' : 'is-empty'}${cellActive ? ' is-active' : ''}${cellMatch ? ' is-case-match' : ''}`,
            textContent: count > 0 ? String(count) : '·',
            title: `${row.title} × Q${q}: ${count} ${count === 1 ? 'case' : 'cases'}`,
            dataset: { group: row.id, question: String(q) },
            onClick: () => toggleCellFilter(row.id, q),
          }),
        );
      }),
    ]);
    tbody.appendChild(tr);
  }
  table.appendChild(tbody);
  dom.matrixContainer.appendChild(table);

  const openGroups = matrix.rows.filter((r) => r.caseIds.length === 0).length;
  dom.matrixFoot.textContent =
    openGroups > 0
      ? `Click any cell, group, or Q header to filter · ${openGroups} empty ${openGroups === 1 ? 'group' : 'groups'}`
      : 'Click any cell, group, or Q header to filter';
}

function toggleGroupFilter(groupId) {
  if (state.filter.group === groupId && state.filter.question == null) {
    state.filter.group = null;
  } else {
    state.filter.group = groupId;
    state.filter.question = null;
  }
  renderAll();
}

function toggleQuestionFilter(q) {
  if (state.filter.question === q && state.filter.group == null) {
    state.filter.question = null;
  } else {
    state.filter.question = q;
  }
  renderAll();
}

function toggleCellFilter(groupId, q) {
  if (state.filter.group === groupId && state.filter.question === q) {
    state.filter.group = null;
    state.filter.question = null;
  } else {
    state.filter.group = groupId;
    state.filter.question = q;
  }
  renderAll();
}

function togglePeerFilter(peer) {
  const cur = state.filter.peer;
  if (cur && cur.type === peer.type && cur.id === peer.id && (cur.verdict || null) === (peer.verdict || null)) {
    state.filter.peer = null;
  } else {
    state.filter.peer = peer;
  }
  renderAll();
}

function renderFilterCard() {
  const active = hasActiveFilters();
  dom.filterCard.hidden = !active;
  dom.filterStrip.innerHTML = '';
  if (!active) return;

  if (state.filter.group) {
    const groupMeta = state.catalog.groupsById.get(state.filter.group);
    const label = state.filter.group === UNGROUPED_ID ? 'No group' : groupMeta ? groupMeta.title : state.filter.group;
    dom.filterStrip.appendChild(
      makeFilterChip(`Group: ${label}`, () => {
        state.filter.group = null;
        renderAll();
      }),
    );
  }
  if (state.filter.question != null) {
    dom.filterStrip.appendChild(
      makeFilterChip(`Question: Q${state.filter.question}`, () => {
        state.filter.question = null;
        renderAll();
      }),
    );
  }
  if (state.filter.peer) {
    const p = state.filter.peer;
    const prefix = p.type === 'kind' ? 'Peer kind' : p.type === 'method' ? 'Peer method' : 'Peer rule';
    dom.filterStrip.appendChild(
      makeFilterChip(`${prefix}: ${p.label || p.id}`, () => {
        state.filter.peer = null;
        renderAll();
      }),
    );
  }
}

function makeFilterChip(label, onRemove) {
  return el('span', { className: 'filter-chip' }, [
    el('span', { textContent: label }),
    el('button', {
      type: 'button',
      className: 'filter-chip-close',
      textContent: '×',
      'aria-label': `Remove ${label}`,
      onClick: onRemove,
    }),
  ]);
}

/* ---------- Interactive SVG Graph ---------- */

function computeHighlights() {
  const { catalog, activeLayers, selectedId, filter } = state;
  const filtering = hasActiveFilters();

  let matchedCaseIds = null;
  let filterNodes = null;
  let filterEdges = null;

  if (filtering) {
    matchedCaseIds = filterCases(catalog, filter);
    filterNodes = new Set(matchedCaseIds);
    filterEdges = new Set();

    // Include the peer hub itself if peer filter is active.
    if (filter.peer) {
      const hubId = `${filter.peer.type}:${filter.peer.id}`;
      if (catalog.nodesById.has(hubId) && activeLayers.has(filter.peer.type)) {
        filterNodes.add(hubId);
      }
    }

    for (const edge of catalog.edges) {
      if (!activeLayers.has(edge.layer)) continue;
      if (matchedCaseIds.has(edge.source)) {
        const other = catalog.nodesById.get(edge.target);
        if (other && activeLayers.has(other.layer)) {
          filterNodes.add(edge.target);
          filterEdges.add(edge.id);
        }
      }
    }
  }

  let focusNodes = null;
  let focusEdges = null;
  if (selectedId && catalog.nodesById.has(selectedId)) {
    const hood = getNeighborhood(catalog, selectedId, activeLayers);
    focusNodes = hood.nodeIds;
    focusEdges = hood.edgeIds;
  }

  // Combine selection 1-hop and active filter cleanly:
  // If peer filter is active while a case is selected, highlight all peer cases + the shared hub + selected neighborhood.
  if (focusNodes && filterNodes) {
    if (filter.peer) {
      const unionNodes = new Set([...focusNodes, ...filterNodes]);
      const unionEdges = new Set([...focusEdges, ...filterEdges]);
      return { activeNodes: unionNodes, activeEdges: unionEdges, peerCaseIds: matchedCaseIds };
    }
    const interNodes = new Set([...focusNodes].filter((id) => filterNodes.has(id)));
    interNodes.add(selectedId);
    const interEdges = new Set([...focusEdges].filter((id) => filterEdges.has(id)));
    return { activeNodes: interNodes, activeEdges: interEdges, peerCaseIds: null };
  }

  if (focusNodes) {
    return { activeNodes: focusNodes, activeEdges: focusEdges, peerCaseIds: null };
  }
  if (filterNodes) {
    return { activeNodes: filterNodes, activeEdges: filterEdges, peerCaseIds: filter.peer ? matchedCaseIds : null };
  }
  return { activeNodes: null, activeEdges: null, peerCaseIds: null };
}

function edgePathD(edge) {
  const a = state.positions.get(edge.source);
  const b = state.positions.get(edge.target);
  if (!a || !b) return '';
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const dist = Math.sqrt(dx * dx + dy * dy) || 1;
  const nx = -dy / dist;
  const ny = dx / dist;

  let bend = 0;
  if (edge.parallelTotal > 1) {
    const offset = edge.parallelIndex - (edge.parallelTotal - 1) / 2;
    bend = offset * 34;
  } else if (edge.layer === 'method') {
    bend = 14;
  } else if (edge.layer === 'rule') {
    bend = -14;
  }

  const mx = (a.x + b.x) / 2 + nx * bend;
  const my = (a.y + b.y) / 2 + ny * bend;
  return `M ${a.x} ${a.y} Q ${mx} ${my} ${b.x} ${b.y}`;
}

function edgeColor(edge) {
  if (edge.kind === 'hypothesis') return verdictColor(edge.verdict);
  if (edge.kind === 'method') return COLORS.method;
  if (edge.kind === 'rule') return COLORS.rule;
  return COLORS.border;
}

function renderGraph() {
  const { catalog, activeLayers, selectedId } = state;
  const { activeNodes, activeEdges, peerCaseIds } = computeHighlights();

  dom.edgesGroup.innerHTML = '';
  dom.nodesGroup.innerHTML = '';

  // Render visible edges.
  for (const edge of catalog.edges) {
    if (!activeLayers.has(edge.layer)) continue;
    const srcNode = catalog.nodesById.get(edge.source);
    const dstNode = catalog.nodesById.get(edge.target);
    if (!srcNode || !dstNode || !activeLayers.has(srcNode.layer) || !activeLayers.has(dstNode.layer)) continue;

    const d = edgePathD(edge);
    const dimmed = activeEdges ? !activeEdges.has(edge.id) : false;
    const focused = activeEdges ? activeEdges.has(edge.id) : false;

    const g = svgEl('g', { 'data-edge-id': edge.id });
    const strokeWidth = focused ? 2.6 : edge.kind === 'hypothesis' ? 2.1 : 1.8;
    const attrs = {
      d,
      class: `graph-edge${dimmed ? ' is-dimmed' : ''}${focused ? ' is-focused' : ''}`,
      stroke: edgeColor(edge),
      'stroke-width': strokeWidth,
      'stroke-opacity': dimmed ? 0.14 : focused ? 0.95 : 0.72,
    };
    if (edge.kind === 'rule' && edge.relation === 'extended') {
      attrs['stroke-dasharray'] = '6 4';
    }

    const visiblePath = svgEl('path', attrs);
    const hitPath = svgEl('path', { d, class: 'graph-edge-hit' });

    hitPath.addEventListener('mouseenter', (evt) => showEdgeTooltip(edge, evt));
    hitPath.addEventListener('mousemove', (evt) => positionEdgeTooltip(evt));
    hitPath.addEventListener('mouseleave', hideEdgeTooltip);
    hitPath.addEventListener('click', (evt) => {
      evt.stopPropagation();
      selectNode(edge.source);
    });

    g.appendChild(visiblePath);
    g.appendChild(hitPath);
    dom.edgesGroup.appendChild(g);
  }

  // Render visible nodes (hubs first, cases on top for clean readability).
  const orderedNodes = [...catalog.nodes]
    .filter((n) => activeLayers.has(n.layer))
    .sort((a, b) => (a.layer === 'case' ? 1 : 0) - (b.layer === 'case' ? 1 : 0));

  for (const node of orderedNodes) {
    const pos = state.positions.get(node.id);
    if (!pos) continue;

    const dimmed = activeNodes ? !activeNodes.has(node.id) : false;
    const isSelected = selectedId === node.id;
    const isPeer = Boolean(peerCaseIds && peerCaseIds.has(node.id) && !isSelected);
    const isUnused = node.layer !== 'case' && node.degree === 0;

    const g = svgEl('g', {
      class: `graph-node layer-${node.layer}${dimmed ? ' is-dimmed' : ''}${isSelected ? ' is-selected' : ''}${isPeer ? ' is-peer' : ''}${isUnused ? ' is-unused' : ''}`,
      transform: `translate(${pos.x}, ${pos.y})`,
      'data-node-id': node.id,
      tabindex: '0',
      role: 'button',
      'aria-label': `${node.layer}: ${node.label}`,
    });

    if (node.layer === 'case') {
      drawCaseNode(g, node);
    } else {
      drawHubNode(g, node);
    }

    g.addEventListener('pointerdown', (evt) => startNodeDrag(evt, node));
    g.addEventListener('keydown', (evt) => {
      if (evt.key === 'Enter' || evt.key === ' ') {
        evt.preventDefault();
        selectNode(node.id);
      }
    });

    dom.nodesGroup.appendChild(g);
  }

  applyViewportTransform();
}

function drawCaseNode(g, node) {
  const r = node.radius;
  const ringR = r + 3.5;

  // Selection halo.
  g.appendChild(svgEl('circle', { class: 'node-halo', r: ringR + 5 }));

  // Base paper disc.
  g.appendChild(
    svgEl('circle', {
      class: 'node-body',
      r,
      fill: COLORS.card,
      stroke: COLORS.border,
      'stroke-width': 1.2,
    }),
  );

  // Segmented verdict-mix ring.
  const { supported, rejected, cannot_tell: cannotTell } = node.verdicts;
  const total = supported + rejected + cannotTell;
  const circ = 2 * Math.PI * ringR;
  if (total === 0) {
    g.appendChild(
      svgEl('circle', {
        r: ringR,
        fill: 'none',
        stroke: COLORS.border,
        'stroke-width': 4,
      }),
    );
  } else {
    const segments = [
      { count: supported, color: COLORS.supported },
      { count: rejected, color: COLORS.rejected },
      { count: cannotTell, color: COLORS.cannot_tell },
    ].filter((s) => s.count > 0);

    let offset = 0;
    const gap = segments.length > 1 ? 2.2 : 0;
    for (const seg of segments) {
      const len = Math.max(1.5, (seg.count / total) * circ - gap);
      g.appendChild(
        svgEl('circle', {
          r: ringR,
          fill: 'none',
          stroke: seg.color,
          'stroke-width': 4.5,
          'stroke-dasharray': `${len} ${circ - len}`,
          'stroke-dashoffset': -offset,
          transform: 'rotate(-90)',
        }),
      );
      offset += (seg.count / total) * circ;
    }
  }

  // Inside count + Q badge.
  const countText = svgEl('text', {
    class: 'node-label',
    y: -1,
    'font-size': '13',
  });
  countText.textContent = `${node.hypothesisCount}H`;
  g.appendChild(countText);

  const qText = svgEl('text', {
    class: 'node-sublabel',
    y: 11,
  });
  qText.textContent = node.questions.map((q) => `Q${q}`).join('·');
  g.appendChild(qText);

  // Pill label cleanly below the case disc.
  const labelText = node.label.length > 22 ? `${node.label.slice(0, 21)}…` : node.label;
  const pillW = Math.max(70, Math.min(180, labelText.length * 7 + 18));
  const labelY = ringR + 14;
  g.appendChild(
    svgEl('rect', {
      class: 'node-label-bg',
      x: -pillW / 2,
      y: labelY - 9,
      width: pillW,
      height: 19,
      rx: 4,
    }),
  );
  const label = svgEl('text', { class: 'node-label', y: labelY + 4 });
  label.textContent = labelText;
  g.appendChild(label);
}

function drawHubNode(g, node) {
  const text = node.label;
  const sub =
    node.layer === 'kind'
      ? node.rawId
      : node.layer === 'method'
        ? `${node.caseIds.length} ${node.caseIds.length === 1 ? 'case' : 'cases'}`
        : `${node.addedBy.length}+ / ${node.extendedBy.length}~`;

  const w = Math.max(88, Math.min(176, Math.max(text.length, sub.length) * 6.8 + 24));
  const h = 36;
  const rx = node.layer === 'kind' ? 16 : node.layer === 'method' ? 7 : 4;
  const fill =
    node.layer === 'kind'
      ? COLORS.kindSoft
      : node.layer === 'method'
        ? COLORS.methodSoft
        : COLORS.ruleSoft;
  const stroke =
    node.layer === 'kind'
      ? COLORS.kind
      : node.layer === 'method'
        ? COLORS.method
        : COLORS.rule;

  g.appendChild(
    svgEl('rect', {
      class: 'node-halo',
      x: -w / 2 - 4,
      y: -h / 2 - 4,
      width: w + 8,
      height: h + 8,
      rx: rx + 3,
    }),
  );

  g.appendChild(
    svgEl('rect', {
      class: 'node-body',
      x: -w / 2,
      y: -h / 2,
      width: w,
      height: h,
      rx,
      fill,
      stroke,
      'stroke-width': 1.5,
    }),
  );

  const titleEl = svgEl('text', {
    class: 'node-label',
    y: -2,
    fill: stroke,
  });
  titleEl.textContent = text;
  g.appendChild(titleEl);

  const subEl = svgEl('text', {
    class: 'node-sublabel',
    y: 11,
  });
  subEl.textContent = sub;
  g.appendChild(subEl);
}

function showEdgeTooltip(edge, evt) {
  const caseNode = state.catalog.casesById.get(edge.caseId);
  const caseLabel = caseNode ? caseNode.label : edge.caseId;
  dom.edgeTooltip.innerHTML = '';

  if (edge.kind === 'hypothesis') {
    const kindMeta = state.catalog.kindsById.get(edge.kindId);
    dom.edgeTooltip.appendChild(
      el('div', { className: 'edge-tooltip-head' }, [
        el('span', { className: 'mono', textContent: `${caseLabel} · ${edge.hypothesisId}` }),
        el('span', {
          style: `color:${verdictColor(edge.verdict)};font-weight:700`,
          textContent: formatVerdict(edge.verdict),
        }),
      ]),
    );
    dom.edgeTooltip.appendChild(
      el('div', {
        className: 'edge-tooltip-body',
        textContent: edge.statement || (kindMeta ? kindMeta.title : edge.kindId),
      }),
    );
    if (edge.deciding_text) {
      dom.edgeTooltip.appendChild(
        el('div', {
          className: 'edge-tooltip-body',
          style: 'margin-top:4px;color:var(--muted)',
          textContent: `Deciding: ${edge.deciding_text}`,
        }),
      );
    }
  } else if (edge.kind === 'method') {
    dom.edgeTooltip.appendChild(
      el('div', { className: 'edge-tooltip-head' }, [
        el('span', { textContent: `${caseLabel} → ${edge.methodId}` }),
      ]),
    );
    dom.edgeTooltip.appendChild(
      el('div', {
        className: 'edge-tooltip-body',
        textContent: edge.note ? `Note: ${edge.note}` : 'Used in this case (no case-specific method note).',
      }),
    );
  } else if (edge.kind === 'rule') {
    dom.edgeTooltip.appendChild(
      el('div', { className: 'edge-tooltip-head' }, [
        el('span', { textContent: `${caseLabel} → ${edge.ruleId}` }),
      ]),
    );
    dom.edgeTooltip.appendChild(
      el('div', {
        className: 'edge-tooltip-body',
        textContent: edge.relation === 'added' ? 'Added by this case (solid plum)' : 'Extended by this case (dashed plum)',
      }),
    );
  }

  dom.edgeTooltip.hidden = false;
  positionEdgeTooltip(evt);
}

function positionEdgeTooltip(evt) {
  const stageRect = dom.svg.getBoundingClientRect();
  const x = Math.min(stageRect.width - 310, Math.max(12, evt.clientX - stageRect.left + 14));
  const y = Math.min(stageRect.height - 96, Math.max(12, evt.clientY - stageRect.top + 14));
  dom.edgeTooltip.style.left = `${x}px`;
  dom.edgeTooltip.style.top = `${y}px`;
}

function hideEdgeTooltip() {
  dom.edgeTooltip.hidden = true;
}

/* ---------- Pan, Zoom, Fit & Node Drag ---------- */

function applyViewportTransform() {
  const { tx, ty, scale } = state.view;
  dom.viewport.setAttribute('transform', `translate(${tx}, ${ty}) scale(${scale})`);
}

function fitGraphToView() {
  if (!state.catalog || state.positions.size === 0) return;
  const visibleNodes = state.catalog.nodes.filter((n) => state.activeLayers.has(n.layer));
  if (visibleNodes.length === 0) return;

  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  for (const n of visibleNodes) {
    const p = state.positions.get(n.id);
    if (!p) continue;
    const padX = n.layer === 'case' ? 86 : 95;
    const padY = n.layer === 'case' ? 68 : 42;
    minX = Math.min(minX, p.x - padX);
    maxX = Math.max(maxX, p.x + padX);
    minY = Math.min(minY, p.y - padY);
    maxY = Math.max(maxY, p.y + padY);
  }

  const rect = dom.svg.getBoundingClientRect();
  const w = rect.width || 720;
  const h = rect.height || 620;
  const topInset = 56;
  const bottomInset = state.tourActive ? 96 : 26;
  const availW = Math.max(240, w - 40);
  const availH = Math.max(240, h - topInset - bottomInset);
  const contentW = Math.max(120, maxX - minX);
  const contentH = Math.max(120, maxY - minY);
  const scale = Math.min(1.22, Math.max(0.14, Math.min(availW / contentW, availH / contentH)));
  const cx = (minX + maxX) / 2;
  const cy = (minY + maxY) / 2;

  state.view = {
    scale,
    tx: w / 2 - cx * scale,
    ty: topInset + availH / 2 - cy * scale,
  };
  applyViewportTransform();
}

function zoomBy(factor, clientX = null, clientY = null) {
  const rect = dom.svg.getBoundingClientRect();
  const px = clientX != null ? clientX - rect.left : rect.width / 2;
  const py = clientY != null ? clientY - rect.top : rect.height / 2;
  const nextScale = Math.min(2.6, Math.max(0.35, state.view.scale * factor));
  const ratio = nextScale / state.view.scale;
  state.view = {
    scale: nextScale,
    tx: px - (px - state.view.tx) * ratio,
    ty: py - (py - state.view.ty) * ratio,
  };
  applyViewportTransform();
}

function startNodeDrag(evt, node) {
  if (evt.button !== 0) return;
  evt.stopPropagation();
  const startPos = state.positions.get(node.id);
  if (!startPos) return;
  state.drag = {
    kind: 'node',
    nodeId: node.id,
    startClientX: evt.clientX,
    startClientY: evt.clientY,
    originX: startPos.x,
    originY: startPos.y,
    moved: false,
  };
  dom.svg.setPointerCapture(evt.pointerId);
}

function handleSvgPointerDown(evt) {
  if (evt.button !== 0) return;
  state.drag = {
    kind: 'pan',
    startClientX: evt.clientX,
    startClientY: evt.clientY,
    originTx: state.view.tx,
    originTy: state.view.ty,
    moved: false,
  };
  dom.svg.classList.add('is-panning');
  dom.svg.setPointerCapture(evt.pointerId);
}

function handleSvgPointerMove(evt) {
  if (!state.drag) return;
  const dx = evt.clientX - state.drag.startClientX;
  const dy = evt.clientY - state.drag.startClientY;
  if (Math.abs(dx) > 3 || Math.abs(dy) > 3) {
    state.drag.moved = true;
  }

  if (state.drag.kind === 'pan') {
    state.view.tx = state.drag.originTx + dx;
    state.view.ty = state.drag.originTy + dy;
    applyViewportTransform();
  } else if (state.drag.kind === 'node') {
    const pos = state.positions.get(state.drag.nodeId);
    if (!pos) return;
    pos.x = state.drag.originX + dx / state.view.scale;
    pos.y = state.drag.originY + dy / state.view.scale;
    updateMovedNodeGeometry(state.drag.nodeId);
  }
}

function updateMovedNodeGeometry(nodeId) {
  const pos = state.positions.get(nodeId);
  if (!pos) return;
  const nodeGroup = dom.nodesGroup.querySelector(`[data-node-id="${CSS.escape(nodeId)}"]`);
  if (nodeGroup) {
    nodeGroup.setAttribute('transform', `translate(${pos.x}, ${pos.y})`);
  }
  const incident = state.catalog.adjacency.get(nodeId) || [];
  for (const edge of incident) {
    const edgeGroup = dom.edgesGroup.querySelector(`[data-edge-id="${CSS.escape(edge.id)}"]`);
    if (!edgeGroup) continue;
    const d = edgePathD(edge);
    for (const path of edgeGroup.querySelectorAll('path')) {
      path.setAttribute('d', d);
    }
  }
}

function handleSvgPointerUp(evt) {
  if (!state.drag) return;
  const finished = state.drag;
  state.drag = null;
  dom.svg.classList.remove('is-panning');
  try {
    dom.svg.releasePointerCapture(evt.pointerId);
  } catch {
    // Pointer capture already released.
  }

  if (!finished.moved) {
    if (finished.kind === 'node') {
      selectNode(finished.nodeId);
    } else if (finished.kind === 'pan') {
      state.selectedId = null;
      state.filter.peer = null;
      renderAll();
    }
  }
}

/* ---------- Inspector Panel ---------- */

function selectNode(nodeId) {
  if (!state.catalog || !state.catalog.nodesById.has(nodeId)) return;
  const node = state.catalog.nodesById.get(nodeId);
  // Ensure the node's layer is visible when selected via search, inspector, or tour.
  state.activeLayers.add(node.layer);
  state.selectedId = nodeId;
  // Clear peer filter when jumping to a non-case node so the 1-hop neighborhood is crisp.
  if (node.layer !== 'case') {
    state.filter.peer = null;
  }
  renderAll();
}

function renderInspector() {
  if (!state.catalog) {
    renderEmptyInspector();
    return;
  }
  const node = state.selectedId ? state.catalog.nodesById.get(state.selectedId) : null;
  if (!node) {
    renderEmptyInspector();
    return;
  }

  dom.inspector.innerHTML = '';
  if (node.layer === 'case') renderCaseInspector(node);
  else if (node.layer === 'kind') renderKindInspector(node);
  else if (node.layer === 'method') renderMethodInspector(node);
  else if (node.layer === 'rule') renderRuleInspector(node);
}

function renderEmptyInspector() {
  dom.inspector.innerHTML = '';
  const wrap = el('div', { className: 'empty-guide' }, [
    el('h2', { textContent: 'Inspect any node' }),
    el('p', {
      textContent:
        'Click a case, hypothesis kind, method, or rule in the graph to highlight its 1-hop neighborhood and inspect details here.',
    }),
  ]);

  if (state.catalog && state.catalog.casesById.size > 0) {
    const list = el('div', { className: 'link-list' });
    for (const c of state.catalog.casesById.values()) {
      list.appendChild(
        el(
          'button',
          {
            type: 'button',
            className: 'link-row',
            onClick: () => selectNode(c.id),
          },
          [
            el('span', { className: 'link-row-title', textContent: c.label }),
            el('span', {
              className: 'link-row-sub',
              textContent: `${c.machineTitle || c.machine || 'case'} · ${c.questions.map((q) => `Q${q}`).join(', ')} · ${c.hypothesisCount}H`,
            }),
          ],
        ),
      );
    }
    wrap.appendChild(
      el('div', { className: 'inspector-section' }, [
        el('h3', { className: 'inspector-section-title', textContent: 'Exported cases' }),
        list,
      ]),
    );
  }

  wrap.appendChild(
    el('div', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: 'Keyboard shortcuts' }),
      el('div', { className: 'shortcut-grid' }, [
        el('span', { className: 'kbd', textContent: '/ or ⌘K' }),
        el('span', { textContent: 'Focus instant search' }),
        el('span', { className: 'kbd', textContent: 'T' }),
        el('span', { textContent: 'Start or toggle presentation tour' }),
        el('span', { className: 'kbd', textContent: '← / →' }),
        el('span', { textContent: 'Step through tour stops' }),
        el('span', { className: 'kbd', textContent: 'Esc' }),
        el('span', { textContent: 'Close lightbox, tour, or clear selection' }),
      ]),
    ]),
  );

  dom.inspector.appendChild(wrap);
}

function renderInspectorHeader(layer, label, idText, subtitle) {
  return el('div', { className: 'inspector-head' }, [
    el('div', {}, [
      el('span', { className: `layer-badge layer-${layer}`, textContent: layer === 'kind' ? 'Hypothesis kind' : layer }),
      el('h2', { className: 'inspector-title', textContent: label }),
      el('div', { className: 'inspector-id', textContent: idText }),
      subtitle ? el('p', { className: 'inspector-subtitle', textContent: subtitle }) : null,
    ]),
    el('button', {
      type: 'button',
      className: 'inspector-close',
      textContent: '×',
      'aria-label': 'Close inspector',
      onClick: () => {
        state.selectedId = null;
        state.filter.peer = null;
        renderAll();
      },
    }),
  ]);
}

function renderMediaPreview(caseNode) {
  const media = resolveMedia(state.catalog, caseNode);
  if (!media) return null;

  const primaryUrl = resolveAssetUrl(media.src);
  const fallbackUrl = media.fallback ? resolveAssetUrl(media.fallback) : null;

  const img = el('img', {
    className: 'media-img',
    src: primaryUrl,
    alt: media.alt,
    loading: 'lazy',
  });
  let usedFallback = false;
  img.addEventListener('error', () => {
    if (fallbackUrl && !usedFallback) {
      usedFallback = true;
      img.src = fallbackUrl;
    } else {
      card.hidden = true;
    }
  });

  const frameBtn = el(
    'button',
    {
      type: 'button',
      className: 'media-frame',
      title: 'Click to expand preview',
      onClick: () => openLightbox(img.src, media.alt, media.caption || media.alt),
    },
    img,
  );

  const card = el('div', { className: 'media-card', dataset: { mediaMatch: media.matchedBy } }, [
    frameBtn,
    el('div', { className: 'media-caption-bar' }, [
      el('span', { textContent: media.caption || media.alt }),
      el('span', { className: 'media-match-tag', textContent: `${media.matchedBy}: ${media.matchedKey}` }),
    ]),
  ]);

  return el('section', { className: 'inspector-section' }, [
    el('h3', { className: 'inspector-section-title', textContent: 'Animated preview' }),
    card,
  ]);
}

function renderCaseInspector(node) {
  dom.inspector.appendChild(renderInspectorHeader('case', node.label, node.rawId, node.title));

  // Media preview (hidden cleanly if no match).
  const mediaSection = renderMediaPreview(node);
  if (mediaSection) dom.inspector.appendChild(mediaSection);

  // Active peer filter banner if active.
  if (state.filter.peer) {
    const peers = getPeerCases(state.catalog, state.filter.peer);
    dom.inspector.appendChild(
      el('div', { className: 'peer-banner' }, [
        el('span', {
          textContent: `Peer filter (${state.filter.peer.type}: ${state.filter.peer.label || state.filter.peer.id}) · ${peers.length} ${peers.length === 1 ? 'case' : 'cases'}`,
        }),
        el('button', {
          type: 'button',
          className: 'filter-reset-link',
          textContent: 'Clear',
          onClick: () => {
            state.filter.peer = null;
            renderAll();
          },
        }),
      ]),
    );
  }

  // Metadata summary grid.
  const metaRows = [
    ['Group', node.groupTitle || 'No group'],
    ['Machine', node.machineTitle || node.machine || '—'],
    ['Part', [...new Set([node.part, ...node.parts].filter(Boolean))].join(', ') || '—'],
    ['Questions', node.questions.map((q) => `Q${q}`).join(', ') || '—'],
    ['Goes wrong', node.goes_wrong.join(', ') || '—'],
    ['Faults from', node.faults_from.join(', ') || '—'],
    ['Hold-back', node.hold_back.join(', ') || '—'],
    ['Records', node.records.join(', ') || '—'],
  ];
  const grid = el('div', { className: 'meta-grid' });
  for (const [label, value] of metaRows) {
    grid.appendChild(el('span', { className: 'meta-label', textContent: label }));
    grid.appendChild(el('span', { className: 'meta-val', textContent: value }));
  }
  dom.inspector.appendChild(grid);

  // Verdict bar.
  const { supported, rejected, cannot_tell: cannotTell, total } = node.verdicts;
  const bar = el('div', { className: 'verdict-bar' });
  if (total > 0) {
    if (supported > 0) bar.appendChild(el('div', { className: 'verdict-seg-supported', style: `width:${(supported / total) * 100}%` }));
    if (rejected > 0) bar.appendChild(el('div', { className: 'verdict-seg-rejected', style: `width:${(rejected / total) * 100}%` }));
    if (cannotTell > 0) bar.appendChild(el('div', { className: 'verdict-seg-cannot_tell', style: `width:${(cannotTell / total) * 100}%` }));
  }
  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: `Hypotheses (${node.hypotheses.length})` }),
      bar,
      el('div', { className: 'verdict-counts' }, [
        el('span', { className: 'verdict-count-supported', textContent: `${supported} supported` }),
        el('span', { className: 'verdict-count-rejected', textContent: `${rejected} rejected` }),
        el('span', { className: 'verdict-count-cannot_tell', textContent: `${cannotTell} cannot tell` }),
      ]),
      ...node.hypotheses.map((hyp) => {
        const kindMeta = hyp.kind ? state.catalog.kindsById.get(hyp.kind) : null;
        const kindLabel = kindMeta ? kindMeta.title : hyp.kind || 'no kind';
        const isPeerActive =
          state.filter.peer && state.filter.peer.type === 'kind' && state.filter.peer.id === hyp.kind;
        const peerCount = hyp.kind ? getPeerCases(state.catalog, { type: 'kind', id: hyp.kind }).length : 0;

        return el('div', { className: 'detail-card' }, [
          el('div', { className: 'detail-card-head' }, [
            el('span', { className: 'mono', style: 'font-weight:700', textContent: hyp.id }),
            hyp.kind
              ? el('button', {
                  type: 'button',
                  className: `pill-btn verdict-${hyp.verdict}${isPeerActive ? ' is-active' : ''}`,
                  title: `Highlight ${peerCount} peer ${peerCount === 1 ? 'case' : 'cases'} testing "${kindLabel}"`,
                  dataset: { peerKind: hyp.kind },
                  textContent: `${kindLabel} · ${formatVerdict(hyp.verdict)} (${peerCount})`,
                  onClick: () => togglePeerFilter({ type: 'kind', id: hyp.kind, label: kindLabel }),
                })
              : el('span', { className: `pill-btn verdict-${hyp.verdict}`, textContent: formatVerdict(hyp.verdict) }),
          ]),
          el('p', { className: 'detail-statement', textContent: hyp.statement }),
          hyp.deciding_text ? el('p', { className: 'detail-note', textContent: hyp.deciding_text }) : null,
        ]);
      }),
    ]),
  );

  // Methods section.
  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: `Methods (${node.methodUses.length})` }),
      node.methodUses.length === 0
        ? el('p', { className: 'panel-meta', textContent: 'No methods tagged.' })
        : el(
            'div',
            { className: 'link-list' },
            node.methodUses.map((use) => {
              const isPeerActive =
                state.filter.peer && state.filter.peer.type === 'method' && state.filter.peer.id === use.methodId;
              const peerCount = getPeerCases(state.catalog, { type: 'method', id: use.methodId }).length;
              return el('div', { className: 'detail-card' }, [
                el('div', { className: 'detail-card-head' }, [
                  el('button', {
                    type: 'button',
                    className: `pill-btn pill-method${isPeerActive ? ' is-active' : ''}`,
                    dataset: { peerMethod: use.methodId },
                    title: `Highlight ${peerCount} peer ${peerCount === 1 ? 'case' : 'cases'} using ${use.methodId}`,
                    textContent: `${use.methodId} (${peerCount})`,
                    onClick: () => togglePeerFilter({ type: 'method', id: use.methodId, label: use.methodId }),
                  }),
                  el('button', {
                    type: 'button',
                    className: 'btn-subtle',
                    style: 'border:none;font-size:11px;padding:2px 4px',
                    textContent: 'Inspect →',
                    onClick: () => selectNode(`method:${use.methodId}`),
                  }),
                ]),
                el('p', { className: 'detail-statement', textContent: use.title }),
                use.note ? el('p', { className: 'detail-note', textContent: use.note }) : null,
              ]);
            }),
          ),
    ]),
  );

  // Rules section.
  const hasRules = node.rulesAdded.length > 0 || node.rulesExtended.length > 0;
  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: 'Rules' }),
      !hasRules
        ? el('p', { className: 'panel-meta', textContent: 'No rules added or extended.' })
        : el('div', { className: 'pill-row' }, [
            ...node.rulesAdded.map((rid) => makeRulePill(rid, 'added')),
            ...node.rulesExtended.map((rid) => makeRulePill(rid, 'extended')),
          ]),
    ]),
  );
}

function makeRulePill(ruleId, relation) {
  const isPeerActive =
    state.filter.peer && state.filter.peer.type === 'rule' && state.filter.peer.id === ruleId;
  const peerCount = getPeerCases(state.catalog, { type: 'rule', id: ruleId }).length;
  return el('button', {
    type: 'button',
    className: `pill-btn ${relation === 'added' ? 'pill-rule-added' : 'pill-rule-extended'}${isPeerActive ? ' is-active' : ''}`,
    dataset: { peerRule: ruleId },
    title: `${relation === 'added' ? 'Added' : 'Extended'} · click to highlight ${peerCount} peer ${peerCount === 1 ? 'case' : 'cases'}`,
    textContent: `${ruleId} · ${relation} (${peerCount})`,
    onClick: () => togglePeerFilter({ type: 'rule', id: ruleId, label: ruleId }),
  });
}

function renderKindInspector(node) {
  dom.inspector.appendChild(renderInspectorHeader('kind', node.title, node.rawId, node.means));

  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: 'Verdict tally' }),
      el('div', { className: 'verdict-counts' }, [
        el('span', { className: 'verdict-count-supported', textContent: `${node.verdicts.supported} supported` }),
        el('span', { className: 'verdict-count-rejected', textContent: `${node.verdicts.rejected} rejected` }),
        el('span', { className: 'verdict-count-cannot_tell', textContent: `${node.verdicts.cannot_tell} cannot tell` }),
      ]),
    ]),
  );

  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: `Hypotheses (${node.hypotheses.length})` }),
      node.hypotheses.length === 0
        ? el('p', { className: 'panel-meta', textContent: 'No exported hypotheses of this kind yet.' })
        : el(
            'div',
            { className: 'link-list' },
            node.hypotheses.map((hyp) => {
              const c = state.catalog.casesById.get(hyp.caseId);
              return el(
                'button',
                {
                  type: 'button',
                  className: 'link-row',
                  onClick: () => selectNode(`case:${hyp.caseId}`),
                },
                [
                  el('span', {
                    className: 'link-row-title',
                    textContent: `${c ? c.label : hyp.caseId} · ${hyp.id} (${formatVerdict(hyp.verdict)})`,
                  }),
                  el('span', { className: 'link-row-sub', textContent: hyp.statement }),
                ],
              );
            }),
          ),
    ]),
  );
}

function renderMethodInspector(node) {
  dom.inspector.appendChild(renderInspectorHeader('method', node.title, node.rawId, node.when));

  const grid = el('div', { className: 'meta-grid' }, [
    el('span', { className: 'meta-label', textContent: 'Questions' }),
    el('span', { className: 'meta-val', textContent: node.questions.map((q) => `Q${q}`).join(', ') || '—' }),
    el('span', { className: 'meta-label', textContent: 'Needs' }),
    el('span', {
      className: 'meta-val',
      textContent: node.needs.map((group) => group.join(' or ')).join('; ') || '—',
    }),
  ]);
  dom.inspector.appendChild(grid);

  dom.inspector.appendChild(
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: `Exported cases (${node.cases.length})` }),
      node.cases.length === 0
        ? el('p', { className: 'panel-meta', textContent: 'Not yet used in exported cases.' })
        : el(
            'div',
            { className: 'link-list' },
            node.cases.map((use) =>
              el(
                'button',
                {
                  type: 'button',
                  className: 'link-row',
                  onClick: () => selectNode(`case:${use.id}`),
                },
                [
                  el('span', { className: 'link-row-title', textContent: use.short }),
                  el('span', { className: 'link-row-sub', textContent: use.note || use.id }),
                ],
              ),
            ),
          ),
    ]),
  );
}

function renderRuleInspector(node) {
  dom.inspector.appendChild(
    renderInspectorHeader(
      'rule',
      node.rawId,
      'rule id',
      'Public export includes rule IDs and exported case links only; rule prose stays in the working repository.',
    ),
  );

  const renderCaseLinks = (title, ids) =>
    el('section', { className: 'inspector-section' }, [
      el('h3', { className: 'inspector-section-title', textContent: `${title} (${ids.length})` }),
      ids.length === 0
        ? el('p', { className: 'panel-meta', textContent: 'None in exported catalog.' })
        : el(
            'div',
            { className: 'link-list' },
            ids.map((cid) => {
              const c = state.catalog.casesById.get(cid);
              return el(
                'button',
                {
                  type: 'button',
                  className: 'link-row',
                  onClick: () => selectNode(`case:${cid}`),
                },
                [
                  el('span', { className: 'link-row-title', textContent: c ? c.label : cid }),
                  el('span', { className: 'link-row-sub', textContent: c ? c.title : cid }),
                ],
              );
            }),
          ),
    ]);

  dom.inspector.appendChild(renderCaseLinks('Added by (solid)', node.addedBy));
  dom.inspector.appendChild(renderCaseLinks('Extended by (dashed)', node.extendedBy));
}

/* ---------- Instant Search ---------- */

function updateSearch() {
  const query = dom.searchInput.value;
  dom.searchClear.hidden = query.length === 0;
  if (!state.catalog || !query.trim()) {
    closeSearchResults();
    return;
  }
  state.searchHits = searchCatalog(state.catalog, query);
  state.searchActiveIndex = state.searchHits.length > 0 ? 0 : -1;
  renderSearchResults();
}

function renderSearchResults() {
  dom.searchResults.innerHTML = '';
  if (state.searchHits.length === 0) {
    dom.searchResults.appendChild(el('div', { className: 'search-empty', textContent: 'No matching cases, hypotheses, methods, or rules.' }));
    dom.searchResults.hidden = false;
    return;
  }

  state.searchHits.slice(0, 14).forEach((hit, idx) => {
    const item = el(
      'button',
      {
        type: 'button',
        role: 'option',
        className: `search-item${idx === state.searchActiveIndex ? ' is-active' : ''}`,
        onClick: () => pickSearchHit(hit),
      },
      [
        el('div', { className: 'search-item-head' }, [
          el('span', { className: 'search-item-title', textContent: hit.title }),
          el('span', { className: `layer-badge layer-${hit.layer}`, textContent: hit.layer === 'kind' ? 'kind' : hit.layer }),
        ]),
        el('div', { className: 'search-item-sub', textContent: hit.subtitle }),
      ],
    );
    dom.searchResults.appendChild(item);
  });
  dom.searchResults.hidden = false;
}

function pickSearchHit(hit) {
  closeSearchResults();
  dom.searchInput.blur();
  selectNode(hit.nodeId);
}

function closeSearchResults() {
  dom.searchResults.hidden = true;
  state.searchHits = [];
  state.searchActiveIndex = -1;
}

/* ---------- Presentation Tour ---------- */

function startOrToggleTour() {
  if (!state.catalog || state.catalog.tourStops.length === 0) return;
  if (state.tourActive) {
    exitTour();
  } else {
    state.tourActive = true;
    state.tourIndex = 0;
    applyTourStop(0);
  }
}

function exitTour() {
  state.tourActive = false;
  renderTourBar();
  renderTopSummary();
}

function applyTourStop(index) {
  const stops = state.catalog.tourStops;
  if (!stops || stops.length === 0) return;
  const clamped = ((index % stops.length) + stops.length) % stops.length;
  state.tourIndex = clamped;
  const stop = stops[clamped];

  state.activeLayers = new Set(stop.layers && stop.layers.length > 0 ? stop.layers : ALL_LAYERS);
  state.filter = {
    group: stop.filter?.group ?? null,
    question: stop.filter?.question ?? null,
    peer: stop.filter?.peer ?? null,
  };
  state.selectedId = stop.select && state.catalog.nodesById.has(stop.select) ? stop.select : null;

  renderAll();
  fitGraphToView();
}

function renderTourBar() {
  const stops = state.catalog?.tourStops || [];
  const visible = state.tourActive && stops.length > 0;
  dom.tourBar.hidden = !visible;
  dom.stageControls.classList.toggle('has-tour', visible);
  if (!visible) return;

  const stop = stops[state.tourIndex] || stops[0];
  dom.tourKicker.textContent = `Presentation Tour · ${state.tourIndex + 1} / ${stops.length}`;
  dom.tourTitle.textContent = stop.title;
  dom.tourCaption.textContent = stop.caption;
}

/* ---------- Lightbox ---------- */

function openLightbox(src, alt, caption) {
  dom.lightboxImg.src = src;
  dom.lightboxImg.alt = alt || '';
  dom.lightboxCaption.textContent = caption || '';
  dom.lightbox.hidden = false;
}

function closeLightbox() {
  dom.lightbox.hidden = true;
  dom.lightboxImg.removeAttribute('src');
}

/* ---------- Wire Events ---------- */

dom.searchInput.addEventListener('input', updateSearch);
dom.searchInput.addEventListener('search', updateSearch);
dom.searchInput.addEventListener('focus', () => {
  if (dom.searchInput.value.trim()) updateSearch();
});
dom.searchInput.addEventListener('keydown', (evt) => {
  if (evt.key === 'ArrowDown' && state.searchHits.length > 0) {
    evt.preventDefault();
    state.searchActiveIndex = (state.searchActiveIndex + 1) % Math.min(14, state.searchHits.length);
    renderSearchResults();
  } else if (evt.key === 'ArrowUp' && state.searchHits.length > 0) {
    evt.preventDefault();
    const len = Math.min(14, state.searchHits.length);
    state.searchActiveIndex = (state.searchActiveIndex - 1 + len) % len;
    renderSearchResults();
  } else if (evt.key === 'Enter' && state.searchHits.length > 0) {
    evt.preventDefault();
    const hit = state.searchHits[Math.max(0, state.searchActiveIndex)];
    if (hit) pickSearchHit(hit);
  } else if (evt.key === 'Escape') {
    dom.searchInput.value = '';
    dom.searchClear.hidden = true;
    closeSearchResults();
    dom.searchInput.blur();
  }
});

dom.searchClear.addEventListener('click', () => {
  dom.searchInput.value = '';
  dom.searchClear.hidden = true;
  closeSearchResults();
  dom.searchInput.focus();
});

document.addEventListener('click', (evt) => {
  if (!dom.searchResults.hidden && !evt.target.closest('.search-wrap')) {
    closeSearchResults();
  }
});

dom.tourToggleBtn.addEventListener('click', startOrToggleTour);
dom.tourPrevBtn.addEventListener('click', () => applyTourStop(state.tourIndex - 1));
dom.tourNextBtn.addEventListener('click', () => applyTourStop(state.tourIndex + 1));
dom.tourExitBtn.addEventListener('click', exitTour);

dom.resetAllBtn.addEventListener('click', () => resetAllState());
dom.filterResetBtn.addEventListener('click', () => {
  state.filter = { group: null, question: null, peer: null };
  renderAll();
});

dom.folderInput.addEventListener('change', (evt) => {
  handleFolderSelection(evt.target.files);
  evt.target.value = '';
});
dom.overlayFolderInput.addEventListener('change', (evt) => {
  handleFolderSelection(evt.target.files);
  evt.target.value = '';
});

dom.zoomInBtn.addEventListener('click', () => zoomBy(1.2));
dom.zoomOutBtn.addEventListener('click', () => zoomBy(1 / 1.2));
dom.zoomFitBtn.addEventListener('click', fitGraphToView);
dom.relayoutBtn.addEventListener('click', () => {
  if (!state.catalog) return;
  const rect = dom.svg.getBoundingClientRect();
  state.positions = computeForceLayout(state.catalog.nodes, state.catalog.edges, {
    width: Math.max(760, rect.width || 860),
    height: Math.max(580, rect.height || 660),
  });
  renderGraph();
  fitGraphToView();
});

dom.svg.addEventListener('pointerdown', handleSvgPointerDown);
dom.svg.addEventListener('pointermove', handleSvgPointerMove);
dom.svg.addEventListener('pointerup', handleSvgPointerUp);
dom.svg.addEventListener('pointercancel', handleSvgPointerUp);
dom.svg.addEventListener('wheel', (evt) => {
  evt.preventDefault();
  const factor = evt.deltaY < 0 ? 1.12 : 1 / 1.12;
  zoomBy(factor, evt.clientX, evt.clientY);
}, { passive: false });

dom.lightboxClose.addEventListener('click', closeLightbox);
dom.lightbox.addEventListener('click', (evt) => {
  if (evt.target === dom.lightbox) closeLightbox();
});

window.addEventListener('keydown', (evt) => {
  const inInput = evt.target && (evt.target.tagName === 'INPUT' || evt.target.tagName === 'TEXTAREA');

  if ((evt.metaKey || evt.ctrlKey) && evt.key.toLowerCase() === 'k') {
    evt.preventDefault();
    dom.searchInput.focus();
    dom.searchInput.select();
    return;
  }

  if (evt.key === '/' && !inInput) {
    evt.preventDefault();
    dom.searchInput.focus();
    return;
  }

  if (evt.key === 'Escape') {
    if (!dom.lightbox.hidden) {
      closeLightbox();
    } else if (!dom.searchResults.hidden) {
      closeSearchResults();
    } else if (state.tourActive) {
      exitTour();
    } else if (state.selectedId || hasActiveFilters()) {
      state.selectedId = null;
      state.filter = { group: null, question: null, peer: null };
      renderAll();
    }
    return;
  }

  if (inInput) return;

  if (evt.key.toLowerCase() === 't' && !evt.metaKey && !evt.ctrlKey && !evt.altKey) {
    evt.preventDefault();
    startOrToggleTour();
  } else if (state.tourActive && evt.key === 'ArrowRight') {
    evt.preventDefault();
    applyTourStop(state.tourIndex + 1);
  } else if (state.tourActive && evt.key === 'ArrowLeft') {
    evt.preventDefault();
    applyTourStop(state.tourIndex - 1);
  }
});

window.addEventListener('resize', () => {
  if (state.catalog) fitGraphToView();
});

bootstrapData();
})();
