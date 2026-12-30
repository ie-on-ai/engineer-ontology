// The First checks page: what is picked, and the answer drawn from it. The rules are in
// model.js and the page's own words in words.js. The catalog is read once, at the start, from
// the page's own site; after that the page asks for nothing, and what is picked stays in it.
(function () {
  'use strict';
  const M = window.EaTry;
  const WORDS = window.EaTryWords;
  const FIRST_METHODS = 8;
  const FIRST_RULES = 5;
  /** The label file and the setup file, beside the catalog. Both may be absent. */
  const LABELS_KO = 'labels.ko.json';
  const SETUP = 'first-checks.json';

  const query = new URLSearchParams(location.search);
  const asked = (name, values) => (values.includes(query.get(name)) ? query.get(name) : null);
  const state = {
    lang: asked('lang', ['ko', 'en']) || ((navigator.language || '').toLowerCase().startsWith('ko') ? 'ko' : 'en'),
    theme: asked('theme', ['light', 'dark']) || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'),
    group: null, // null, 'unsure' or a group's id
    kind: null, // null, 'other' or a machine kind's id
    other: '',
    fails: [],
    ticks: [],
    allMethods: false,
    allRules: false,
    allTicks: false,
    notice: '',
  };
  let cat = null; // the catalog, once it is read
  let missing = null; // the files it lacks, when it cannot be read
  let labels = null;
  let setup = { example: null, casesAt: null };

  const byId = (id) => document.getElementById(id);
  const esc = (text) => String(text).replace(/[&<>"']/g, (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch]);
  const t = (key, vars) => M.say(WORDS, state.lang, key, vars);
  const cap = (text) => (text ? text[0].toUpperCase() + text.slice(1) : text);
  let name = null; // the names in the language shown, from model.names

  /** The folder the catalog is read from: `?data=` when it is on this site, else `../export`. */
  function dataFolder() {
    const given = query.get('data');
    if (given) {
      try {
        const folder = new URL(given.endsWith('/') ? given : `${given}/`, location.href);
        if (folder.origin === location.origin) return folder;
      } catch (e) {
        // Not an address: the usual folder is read.
      }
    }
    return new URL('../export/', location.href);
  }

  /** Reads the catalog's files, the label file and the setup file. A file that is not there, or is not JSON, is null. */
  async function loadCatalog() {
    const folder = dataFolder();
    const read = async (file) => {
      try {
        const answer = await fetch(new URL(file, folder), { credentials: 'omit', referrerPolicy: 'no-referrer' });
        return answer.ok ? await answer.json() : null;
      } catch (e) {
        return null;
      }
    };
    const keys = Object.keys(M.FILES);
    const [found, labelFile, setupFile] = await Promise.all([Promise.all(keys.map((key) => read(M.FILES[key]))), read(LABELS_KO), read(SETUP)]);
    const files = {};
    keys.forEach((key, at) => {
      files[key] = found[at];
    });
    return { files, labelFile, setupFile };
  }

  // ---- the questions ----

  function chip(type, group, value, checked, text, title) {
    return `<label class="chip"${title ? ` title="${esc(title)}"` : ''}><input type="${type}" name="${group}" value="${esc(value)}"${checked ? ' checked' : ''}><span>${esc(text)}</span></label>`;
  }

  function drawQuestions() {
    const group = cat.groupById.get(state.group);
    let html = '';
    html += `<section class="step"><h2><span class="step-no">1</span>${esc(t('step1'))}</h2><p class="hint">${esc(t('step1Hint'))}</p><div class="chips" role="radiogroup" aria-label="${esc(t('step1'))}">`;
    for (const g of cat.lists.equipment) html += chip('radio', 'group', g.id, state.group === g.id, name.group(g.id), name.groupDoes(g.id));
    html += chip('radio', 'group', 'unsure', state.group === 'unsure', t('unsure'));
    html += '</div>';
    if (group) {
      if (name.groupDoes(group.id)) html += `<p class="does">${esc(name.groupDoes(group.id))}</p>`;
      html += `<div class="sub"><p class="sub-ask">${esc(t('kindAsk'))}</p><div class="chips" role="radiogroup" aria-label="${esc(t('kindAsk'))}">`;
      for (const m of group.machines || []) html += chip('radio', 'kind', m.id, state.kind === m.id, name.kind(m.id));
      html += chip('radio', 'kind', 'other', state.kind === 'other', t('notListed'));
      html += '</div>';
      if (state.kind === 'other') {
        html += `<label class="field"><span>${esc(t('otherName'))}</span><input id="other-name" type="text" maxlength="${M.NAME_LENGTH}" autocomplete="off" value="${esc(state.other)}"></label><p class="hint">${esc(t('otherHint'))}</p>`;
      }
      html += '</div>';
    }
    html += '</section>';

    html += `<section class="step"><h2><span class="step-no">2</span>${esc(t('step2'))}</h2><p class="hint">${esc(t('step2Hint'))}</p><div class="chips">`;
    for (const f of cat.lists.goes_wrong) html += chip('checkbox', 'fails', f.id, state.fails.includes(f.id), name.fail(f.id), name.failMeans(f.id));
    html += '</div>';
    const picked = cat.lists.goes_wrong.filter((f) => state.fails.includes(f.id) && name.failMeans(f.id));
    if (picked.length) {
      html += '<dl class="means">';
      for (const f of picked) html += `<div><dt>${esc(name.fail(f.id))}</dt><dd>${esc(name.failMeans(f.id))}</dd></div>`;
      html += '</dl>';
    }
    html += '</section>';

    html += `<section class="step"><h2><span class="step-no">3</span>${esc(t('step3'))}</h2><p class="hint">${esc(t('step3Hint'))}</p>`;
    for (const q of cat.dataShape) {
      html += `<fieldset class="shape"><legend>${esc(name.question(q))}</legend><div class="chips">`;
      for (const tick of q.ticks || []) html += chip('checkbox', 'ticks', tick.id, state.ticks.includes(tick.id), cap(name.tick(tick.id)));
      html += '</div></fieldset>';
    }
    html += '</section>';
    byId('questions').innerHTML = html;
  }

  // ---- the answer ----

  function methodRow(method) {
    const [head, rest] = M.splitTitle(name.methodTitle(method));
    const uses = method.cases || [];
    const used = uses.length ? t('usedBy', { n: uses.length }) : t('usedByNone');
    let html = `<li class="row"><div class="row-head"><p class="row-title"><strong>${esc(head)}</strong>${rest ? `<span class="row-rest">: ${esc(rest)}</span>` : ''}</p><p class="row-meta">${esc(used)}</p></div>`;
    if (name.methodWhen(method)) html += `<p class="row-when">${esc(name.methodWhen(method))}</p>`;
    if (uses.length) {
      html += `<details class="fold"><summary>${esc(t('methodUsed'))}</summary><ul class="plain">`;
      for (const use of uses) html += `<li>${esc(use.short || use.id)}${use.note ? `<span class="note" lang="en">: ${esc(use.note)}</span>` : ''}</li>`;
      html += '</ul></details>';
    }
    return `${html}</li>`;
  }

  function verdicts(c) {
    const parts = ['supported', 'rejected', 'cannot_tell'].map((v) => `<span class="verdict v-${v}"><i aria-hidden="true"></i>${esc(t(v))} ${Number(c[v]) || 0}</span>`);
    return `<span class="verdicts">${esc(t('hypotheses', { n: Number(c.hypotheses) || 0 }))}: ${parts.join(' ')}</span>`;
  }

  function caseRow(c, shared) {
    const fails = (c.goes_wrong || []).map(name.fail).join(', ');
    let html = `<li class="row"><div class="row-head"><p class="row-title"><strong lang="en">${esc(c.short || c.id)}</strong></p><p class="row-meta">${esc(name.kind(c.machine))}${fails ? ` · ${esc(fails)}` : ''}</p></div>`;
    if (c.title) html += `<p class="row-when" lang="en">${esc(c.title)}</p>`;
    if (shared) html += `<p class="row-when">${esc(t('sharedTicks', { n: shared.length }))}: ${esc(shared.map(name.tick).join(', '))}</p>`;
    html += `<p class="row-verdicts">${verdicts(c)}</p>`;
    const hypotheses = cat.hypothesesOf.get(c.id) || [];
    html += `<details class="fold"><summary>${esc(t('caseOpen'))}</summary>`;
    if (t('caseEnglish')) html += `<p class="hint">${esc(t('caseEnglish'))}</p>`;
    html += '<ul class="hyps" lang="en">';
    for (const h of hypotheses) {
      const verdict = ['supported', 'rejected', 'cannot_tell'].includes(h.verdict) ? h.verdict : null;
      html += `<li><p><span class="verdict${verdict ? ` v-${verdict}` : ''}"><i aria-hidden="true"></i>${esc(h.id)}${verdict ? ` <span lang="${state.lang}">${esc(t(verdict))}</span>` : ''}</span> ${esc(h.statement || '')}</p>`;
      if (h.deciding_text) html += `<p class="decided"><span lang="${state.lang}">${esc(t('decidedBy'))}:</span> ${esc(h.deciding_text)}</p>`;
      html += '</li>';
    }
    html += '</ul>';
    if (setup.casesAt) html += `<p><a href="${esc(setup.casesAt + encodeURIComponent(c.id))}" target="_blank" rel="noopener noreferrer">${esc(t('caseLink'))}</a></p>`;
    return `${html}</details></li>`;
  }

  function drawAnswer() {
    const a = M.answerOf(cat, state);
    let html = '';
    if (!a.picked) {
      byId('answer').innerHTML = `<p class="empty">${esc(t('emptyAnswer'))}</p>`;
      drawActions();
      drawBar(a);
      return;
    }

    // The methods the data allows.
    html += `<section class="ans"><h2>${esc(t('allowed'))}<span class="count">${a.asked.ticks.length ? a.allowed.length : ''}</span></h2>`;
    if (!a.asked.ticks.length) html += `<p class="hint">${esc(t('allowedAsk'))}</p>`;
    else if (!a.allowed.length) html += `<p class="hint">${esc(t('allowedNone'))}</p>`;
    else {
      const shown = state.allMethods ? a.allowed : a.allowed.slice(0, FIRST_METHODS);
      html += `<ul class="rows">${shown.map(methodRow).join('')}</ul>`;
      if (a.allowed.length > shown.length) html += `<button class="link" type="button" data-more="methods">${esc(t('more', { n: a.allowed.length - shown.length }))}</button>`;
    }
    html += '</section>';

    // The methods one condition short, by what the data would have to gain.
    if (a.oneShort.length) {
      const gains = M.byTick(cat, a.oneShort);
      const shown = state.allTicks ? gains : gains.slice(0, M.FIRST_GAINS);
      html += `<section class="ans"><h2>${esc(t('oneShort'))}<span class="count">${a.oneShort.length}</span></h2><p class="hint">${esc(t('oneShortLead'))}</p><ul class="rows">`;
      for (const gain of shown) {
        html += `<li class="row"><div class="row-head"><p class="row-title"><button class="need" type="button" data-tick="${esc(gain.tick)}">${esc(cap(name.tick(gain.tick)))}</button></p><p class="row-meta">${esc(t('opens', { n: gain.methods.length }))}</p></div>`;
        html += `<details class="fold"><summary>${esc(t('opensShow'))}</summary><ul class="plain">${gain.methods.map((m) => `<li>${esc(name.methodTitle(m))}</li>`).join('')}</ul></details></li>`;
      }
      html += '</ul>';
      if (gains.length > shown.length) html += `<button class="link" type="button" data-more="ticks">${esc(t('moreTicks', { n: gains.length - shown.length }))}</button>`;
      html += '</section>';
    }

    // The nearest closed cases.
    html += `<section class="ans"><h2>${esc(t('nearest'))}</h2>`;
    if (!a.near.bands.length) html += `<p class="hint">${esc(t('nearestAsk'))}</p>`;
    if (a.near.sameGroup === false) html += `<p class="callout">${esc(t('noneInGroup'))}</p>`;
    for (const band of a.near.bands) {
      if (band.by === 'group' && !band.cases.length && a.near.sameGroup === false) continue;
      const of = band.by === 'machine' ? name.kind(band.id) : band.by === 'group' ? name.group(band.id) : band.by === 'fails' ? name.fail(band.id) : '';
      const head = band.by === 'data' ? t('bandData') : t({ machine: 'bandMachine', group: 'bandGroup', fails: 'bandFails' }[band.by], { name: of });
      const above = band.fit - band.cases.length;
      const count = band.cases.length ? t('casesCount', { n: band.cases.length }) : above > 0 ? t('shownAbove', { n: above }) : t('noneInBand');
      html += `<h3>${esc(head)}<span class="count">${esc(count)}</span></h3>`;
      if (band.by === 'data') html += `<p class="hint">${esc(t('bandDataLead'))}</p>`;
      if (band.cases.length) html += `<ul class="rows">${band.cases.map((c, at) => caseRow(c, band.shared ? band.shared[at] : null)).join('')}</ul>`;
    }
    html += '</section>';

    // The mistakes to avoid first: the lessons of the cases listed by name, and of no other.
    if (a.near.bands.some((band) => band.by !== 'data')) {
      html += `<section class="ans"><h2>${esc(t('lessons'))}<span class="count">${a.lessons.rules.length || ''}</span></h2>`;
      if (!a.lessons.rules.length && !a.lessons.reviews.length) html += `<p class="hint">${esc(t('lessonsNone'))}</p>`;
      else {
        html += `<p class="hint">${esc(t('lessonsLead'))}</p>`;
        const shown = state.allRules ? a.lessons.rules : a.lessons.rules.slice(0, FIRST_RULES);
        html += '<ul class="rows rules">';
        for (const rule of shown) {
          const from = rule.cases.map((id) => cat.caseById.get(id)).map((c) => `${c.short || c.id} (${name.kind(c.machine)})`).join('; ');
          html += `<li class="row"><p class="rule-text">${esc(name.rule(rule))}</p><p class="row-when">${esc(t('leftBy'))}: ${esc(from)}</p></li>`;
        }
        html += '</ul>';
        if (a.lessons.rules.length > shown.length) html += `<button class="link" type="button" data-more="rules">${esc(t('more', { n: a.lessons.rules.length - shown.length }))}</button>`;
        if (a.lessons.reviews.length) {
          html += `<details class="fold"><summary>${esc(t('reviews', { n: a.lessons.reviews.length }))}</summary><ul class="plain" lang="en">`;
          for (const review of a.lessons.reviews) {
            const from = cat.caseById.get(review.case);
            html += `<li>${esc(review.text)} <span class="note">(${esc(from.short || from.id)})</span></li>`;
          }
          html += '</ul></details>';
        }
      }
      html += '</section>';
    }
    byId('answer').innerHTML = html;
    drawActions();
    drawBar(a);
  }

  // ---- what is carried away ----

  function drawActions() {
    const text = M.brief(cat, state, state.lang, WORDS, labels);
    const request = M.requestLink(cat, state, state.lang, WORDS, labels);
    let html = `<h2>${esc(t('actions'))}</h2><div class="acts">`;
    html += `<div class="act"><button id="copy" class="btn primary" type="button">${esc(t('copy'))}</button><p class="hint">${esc(t('copyLead'))}</p></div>`;
    html += `<div class="act"><a class="btn" href="${esc(request)}" target="_blank" rel="noopener noreferrer">${esc(t('request'))}</a><p class="hint">${esc(t('requestLead'))}</p></div>`;
    html += `<div class="act"><a class="btn" href="${esc(M.REPOSITORY)}#readme" target="_blank" rel="noopener noreferrer">${esc(t('tryTool'))}</a><p class="hint">${esc(t('tryLead'))}</p></div>`;
    html += '</div>';
    html += `<p id="notice" class="notice" role="status">${esc(state.notice)}</p>`;
    html += `<details id="brief-fold" class="fold"><summary>${esc(t('briefShow'))}</summary><textarea id="brief" readonly rows="14" aria-label="${esc(t('briefShow'))}">${esc(text)}</textarea></details>`;
    byId('actions').innerHTML = html;
  }

  function drawBar(a) {
    byId('bar').innerHTML = `<span>${esc(M.barText(WORDS, state.lang, a))}</span><a href="#answer-top">${esc(t('mobileGo'))}</a>`;
  }

  /** The frame: the title, the switches, and what stands in place of the questions when there is no catalog. */
  function drawFrame() {
    document.documentElement.lang = state.lang;
    document.documentElement.dataset.theme = state.theme;
    document.title = t('title');
    byId('title').textContent = t('title');
    byId('privacy').textContent = t('privacy');
    for (const button of document.querySelectorAll('[data-lang]')) button.setAttribute('aria-pressed', String(button.dataset.lang === state.lang));
    for (const button of document.querySelectorAll('[data-theme-choice]')) {
      button.setAttribute('aria-pressed', String(button.dataset.themeChoice === state.theme));
      button.textContent = t(button.dataset.themeChoice);
    }
    byId('main').hidden = !cat;
    byId('bar').hidden = !cat;
    byId('reset').hidden = !cat;
    byId('example').hidden = !(cat && setup.example);
    byId('stop').hidden = Boolean(cat);
    if (cat) {
      name = M.names(cat, state.lang, labels);
      byId('lead').textContent = t('lead', { cases: cat.cases.length });
      byId('reset').textContent = t('reset');
      byId('answer-top').textContent = t('answer');
      if (setup.example) byId('example').textContent = t('example', { name: setup.example.title[state.lang] });
    } else if (missing) {
      byId('lead').textContent = '';
      byId('stop').innerHTML = `<p>${esc(t('needsExport', { files: missing.join(', ') }))}</p><p>${esc(t('needsExportRun'))}</p><pre><code>ea export --first-checks</code></pre>`;
    } else {
      byId('lead').textContent = '';
      byId('stop').innerHTML = `<p>${esc(t('loading'))}</p>`;
    }
  }

  function draw(all) {
    state.notice = '';
    if (all) drawFrame();
    if (!cat) return;
    if (all) drawQuestions();
    drawAnswer();
  }

  /** Draws everything again and puts the focus back on the control that was used. */
  function drawAndFocus(selector) {
    draw(true);
    const again = document.querySelector(selector);
    if (again) again.focus();
  }

  /** Nothing picked, and nothing unfolded. */
  const cleared = () => ({ group: null, kind: null, other: '', fails: [], ticks: [], allMethods: false, allRules: false, allTicks: false });

  // ---- what the engineer does ----

  document.addEventListener('change', (event) => {
    const input = event.target;
    if (!cat || !input || !input.name) return;
    const same = `input[name="${input.name}"][value="${CSS.escape(input.value)}"]`;
    if (input.name === 'group') {
      state.group = input.value;
      state.kind = null;
      drawAndFocus(same);
    } else if (input.name === 'kind') {
      state.kind = input.value;
      drawAndFocus(input.value === 'other' ? '#other-name' : same);
    } else if (input.name === 'fails' || input.name === 'ticks') {
      const picked = state[input.name].filter((id) => id !== input.value);
      if (input.checked) picked.push(input.value);
      state[input.name] = picked;
      if (input.name === 'fails') drawAndFocus(same);
      else draw(false);
    }
  });

  document.addEventListener('input', (event) => {
    if (cat && event.target.id === 'other-name') {
      state.other = event.target.value;
      draw(false);
    }
  });

  document.addEventListener('click', async (event) => {
    const el = event.target.closest('button');
    if (!el) return;
    if (el.dataset.lang) {
      state.lang = el.dataset.lang;
      draw(true);
    } else if (el.dataset.themeChoice) {
      state.theme = el.dataset.themeChoice;
      draw(true);
    } else if (!cat) {
      return;
    } else if (el.dataset.more) {
      state[{ methods: 'allMethods', ticks: 'allTicks', rules: 'allRules' }[el.dataset.more]] = true;
      draw(false);
    } else if (el.dataset.tick) {
      if (!state.ticks.includes(el.dataset.tick)) state.ticks.push(el.dataset.tick);
      drawAndFocus(`input[name="ticks"][value="${CSS.escape(el.dataset.tick)}"]`);
    } else if (el.id === 'example' && setup.example) {
      Object.assign(state, cleared(), { group: setup.example.group, kind: setup.example.kind, fails: setup.example.fails.slice(), ticks: setup.example.ticks.slice() });
      draw(true);
    } else if (el.id === 'reset') {
      Object.assign(state, cleared());
      draw(true);
    } else if (el.id === 'copy') {
      const box = byId('brief');
      let copied = false;
      try {
        await navigator.clipboard.writeText(box.value);
        copied = true;
      } catch (e) {
        copied = false;
      }
      state.notice = copied ? t('copied') : t('copyFailed');
      byId('notice').textContent = state.notice;
      if (!copied) {
        byId('brief-fold').open = true;
        box.focus();
        box.select();
      }
    }
  });

  /** Reads the catalog once, then draws the page over it. */
  async function start() {
    draw(true);
    const loaded = await loadCatalog();
    const read = M.readCatalog(loaded.files);
    if (read.missing) missing = read.missing;
    else {
      cat = read;
      labels = loaded.labelFile;
      setup = M.readSetup(cat, loaded.setupFile);
    }
    draw(true);
  }

  start();
})();
