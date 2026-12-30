// The First checks page's rules, as plain functions: no document, no request. The browser and
// Node both read this file. Each rule follows a command of `ea`, named beside it, and
// `test.mjs` holds each to that command's own answer.
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.EaTry = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  /** As `ea like --record`: the five nearest, and those that share as many ticks as the fifth. */
  const NEAREST = 5;

  /** How many lines of "what the data could gain" are shown, and carried in the brief. */
  const FIRST_GAINS = 5;

  /** A machine's name as typed is cut to this many characters. */
  const NAME_LENGTH = 200;

  /** A request link is kept under this length, which browsers and the forge both take. */
  const LINK_LENGTH = 6000;

  /** Where a request for a machine is written, and where the tool is. */
  const REPOSITORY = 'https://github.com/ie-on-ai/engineer-ontology';

  /** The catalog's files as `ea export --first-checks` writes them, by the name the page uses. */
  const FILES = {
    cases: 'cases.json',
    records: 'records.json',
    methods: 'methods.json',
    hypotheses: 'hypotheses.json',
    lists: 'lists.json',
    rules: 'rules.json',
    dataShape: 'data-shape.json',
    like: 'like.json',
    lessons: 'lessons.json',
  };

  /** The files that are one object; the others are lists. */
  const OBJECTS = ['lists', 'like'];

  /** The words that may be empty in a language. */
  const MAY_BE_EMPTY = ['caseEnglish'];

  const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value);
  const own = (object, key) => (isObject(object) && Object.prototype.hasOwnProperty.call(object, key) ? object[key] : undefined);
  const list = (value) => (Array.isArray(value) ? value : []);
  const cap = (text) => (text ? text[0].toUpperCase() + text.slice(1) : text);

  /** The catalog, or the names of the files that are not there or are not what they should be. */
  function readCatalog(files) {
    const given = isObject(files) ? files : {};
    const missing = Object.keys(FILES)
      .filter((name) => (OBJECTS.includes(name) ? !isObject(given[name]) : !Array.isArray(given[name])))
      .map((name) => FILES[name]);
    if (missing.length) return { missing };

    const cat = {};
    for (const name of Object.keys(FILES)) cat[name] = given[name];
    cat.lists = { ...cat.lists, equipment: list(cat.lists.equipment), goes_wrong: list(cat.lists.goes_wrong) };
    cat.like = { machines: own(cat.like, 'machines') || {}, groups: own(cat.like, 'groups') || {}, fails: own(cat.like, 'fails') || {} };
    cat.caseById = new Map(cat.cases.map((c) => [c.id, c]));
    cat.groupById = new Map(cat.lists.equipment.map((group) => [group.id, group]));
    cat.groupOf = new Map();
    cat.kindById = new Map();
    for (const group of cat.lists.equipment) {
      for (const kind of list(group.machines)) {
        cat.groupOf.set(kind.id, group.id);
        cat.kindById.set(kind.id, kind);
      }
    }
    cat.failById = new Map(cat.lists.goes_wrong.map((item) => [item.id, item]));
    cat.tickById = new Map(cat.dataShape.flatMap((question) => list(question.ticks).map((tick) => [tick.id, tick])));
    cat.tickOrder = [...cat.tickById.keys()];
    // A case has the ticks of all the records it reads.
    const shapeOf = new Map(cat.records.map((record) => [record.name, list(record.shape)]));
    cat.ticksOf = new Map(cat.cases.map((c) => [c.id, new Set(list(c.records).flatMap((name) => shapeOf.get(name) || []))]));
    cat.hypothesesOf = new Map();
    for (const hypothesis of cat.hypotheses) {
      if (!cat.hypothesesOf.has(hypothesis.case)) cat.hypothesesOf.set(hypothesis.case, []);
      cat.hypothesesOf.get(hypothesis.case).push(hypothesis);
    }
    return cat;
  }

  /** A need is one tick or a list of ticks, any one of which meets it. */
  function needTicks(need) {
    return Array.isArray(need) ? need : [need];
  }

  /** `ea methods --for`: each need has one of its ticks among those picked. */
  function fits(method, ticks) {
    const had = new Set(ticks);
    return list(method.needs).every((need) => needTicks(need).some((tick) => had.has(tick)));
  }

  /** The methods the ticks allow, in the list's order. With nothing ticked, none: the page asks for a tick. */
  function allowed(cat, ticks) {
    if (!list(ticks).length) return [];
    return cat.methods.filter((method) => fits(method, ticks));
  }

  /** The methods exactly one need short, each with the ticks any one of which would meet it. */
  function oneShort(cat, ticks) {
    if (!list(ticks).length) return [];
    const had = new Set(ticks);
    const out = [];
    for (const method of cat.methods) {
      const unmet = list(method.needs).filter((need) => !needTicks(need).some((tick) => had.has(tick)));
      if (unmet.length === 1) out.push({ method, ticks: needTicks(unmet[0]) });
    }
    return out;
  }

  /** What the data could gain, each tick with the methods it would open: the most first, then in the list's order. */
  function byTick(cat, short) {
    const gains = new Map();
    for (const { method, ticks } of short) {
      for (const tick of ticks) {
        if (!gains.has(tick)) gains.set(tick, []);
        gains.get(tick).push(method);
      }
    }
    const order = [...cat.tickOrder, ...[...gains.keys()].filter((tick) => !cat.tickById.has(tick))];
    return order
      .filter((tick) => gains.has(tick))
      .map((tick) => ({ tick, methods: gains.get(tick) }))
      .sort((a, b) => b.methods.length - a.methods.length);
  }

  /**
   * `ea like --all`: a band for the kind, then its group, then each failure; a case is listed
   * once, in the first band that fits it. When no case is listed by name, the cases whose data
   * shares the most ticks, as `ea like --record` lists them.
   */
  function nearest(cat, ask) {
    const fails = list(ask.fails);
    const ticks = [...new Set(list(ask.ticks))];
    const taken = new Set();
    const bands = [];
    const push = (by, id, found) => {
      const fit = list(found).filter((caseId) => cat.caseById.has(caseId));
      const listed = fit.filter((caseId) => !taken.has(caseId));
      listed.forEach((caseId) => taken.add(caseId));
      bands.push({ by, id, fit: fit.length, cases: listed.map((caseId) => cat.caseById.get(caseId)) });
    };
    const group = ask.machine ? cat.groupOf.get(ask.machine) : ask.group;
    if (ask.machine) push('machine', ask.machine, own(cat.like.machines, ask.machine));
    if (group) push('group', group, own(cat.like.groups, group));
    for (const failure of [...new Set(fails)]) push('fails', failure, own(cat.like.fails, failure));

    const sameGroup = group ? list(own(cat.like.groups, group)).some((caseId) => cat.caseById.has(caseId)) : null;
    if (taken.size === 0 && ticks.length) {
      const rows = [];
      for (const c of cat.cases) {
        if (!c.machine) continue; // a case without tags: the tool lists it nowhere
        const of = cat.ticksOf.get(c.id);
        const both = ticks.filter((tick) => of.has(tick));
        if (both.length) rows.push({ c, both });
      }
      rows.sort((a, b) => b.both.length - a.both.length); // stable: cases that share as many stay in id order
      const fifth = rows[NEAREST - 1];
      const listed = fifth ? rows.filter((row) => row.both.length >= fifth.both.length) : rows;
      if (listed.length) bands.push({ by: 'data', id: '', fit: rows.length, cases: listed.map((row) => row.c), shared: listed.map((row) => row.both) });
    }
    return { bands, sameGroup, group: group || null };
  }

  /** The cases the bands list by name, in order: the only cases whose lessons are shown. */
  function nearCases(result) {
    return result.bands.filter((band) => band.by !== 'data').flatMap((band) => band.cases);
  }

  /** The lessons of these cases and no others: each rule once, in the cases' order, then the review lines. */
  function lessonsOf(cat, cases) {
    const rules = new Map();
    const reviews = [];
    for (const { id } of cases) {
      for (const lesson of cat.lessons) {
        if (lesson.case !== id) continue;
        if (lesson.rule) {
          if (!rules.has(lesson.rule)) rules.set(lesson.rule, { rule: lesson.rule, text: lesson.text, cases: [] });
          const entry = rules.get(lesson.rule);
          if (!entry.cases.includes(id)) entry.cases.push(id);
        } else {
          reviews.push({ case: id, text: lesson.text });
        }
      }
    }
    return { rules: [...rules.values()], reviews };
  }

  /**
   * A label of the label file, or the fallback when the file, the id, the field or the text is
   * not there. `kind` is where the labels are: `machines`, or `data_shape.ticks`.
   */
  function label(labels, kind, id, field, fallback) {
    let at = labels;
    for (const part of kind.split('.')) at = own(at, part);
    const of = own(at, id);
    const text = field ? own(of, field) : of;
    return typeof text === 'string' && text.trim() ? text : fallback;
  }

  /** Every id the page can show from this catalog that the label file has no text for. */
  function missingLabels(cat, labels) {
    const out = [];
    const need = (kind, id, field) => {
      if (label(labels, kind, id, field, null) == null) out.push(field ? `${kind}.${id}.${field}` : `${kind}.${id}`);
    };
    for (const group of cat.lists.equipment) {
      need('equipment', group.id, 'title');
      need('equipment', group.id, 'does');
      for (const kind of list(group.machines)) need('machines', kind.id);
    }
    for (const item of cat.lists.goes_wrong) {
      need('goes_wrong', item.id, 'title');
      need('goes_wrong', item.id, 'means');
    }
    for (const question of cat.dataShape) {
      need('data_shape.questions', question.question);
      for (const tick of list(question.ticks)) need('data_shape.ticks', tick.id);
    }
    for (const method of cat.methods) {
      need('methods', method.id, 'title');
      need('methods', method.id, 'when');
    }
    for (const id of new Set(cat.lessons.filter((lesson) => lesson.rule).map((lesson) => lesson.rule))) need('rules', id);
    return out;
  }

  /** The names the page shows, in the language asked: the label file's in Korean, the catalog's own otherwise. */
  function names(cat, lang, labels) {
    const file = lang === 'ko' ? labels : null;
    const title = (map, id) => (map.get(id) && map.get(id).title) || (id == null ? '' : String(id));
    return {
      group: (id) => label(file, 'equipment', id, 'title', title(cat.groupById, id)),
      groupDoes: (id) => cap(label(file, 'equipment', id, 'does', (cat.groupById.get(id) && cat.groupById.get(id).does) || '')),
      kind: (id) => label(file, 'machines', id, null, cap(title(cat.kindById, id))),
      fail: (id) => label(file, 'goes_wrong', id, 'title', cap(title(cat.failById, id))),
      failMeans: (id) => cap(label(file, 'goes_wrong', id, 'means', (cat.failById.get(id) && cat.failById.get(id).means) || '')),
      question: (question) => label(file, 'data_shape.questions', question.question, null, question.asks),
      tick: (id) => label(file, 'data_shape.ticks', id, null, title(cat.tickById, id)),
      methodTitle: (method) => label(file, 'methods', method.id, 'title', cap(method.title)),
      methodWhen: (method) => label(file, 'methods', method.id, 'when', cap(method.when)),
      rule: (rule) => label(file, 'rules', rule.rule, null, rule.text || rule.rule),
    };
  }

  /** One of the page's own words, in the language asked, else in English, with its places filled. */
  function say(words, lang, key, vars) {
    let text = own(own(words, lang), key);
    if (typeof text !== 'string') text = own(own(words, 'en'), key);
    if (typeof text !== 'string') text = key;
    for (const [name, value] of Object.entries(vars || {})) text = text.split(`{${name}}`).join(String(value));
    return text;
  }

  /**
   * The line at the foot of a small screen: how many methods and cases the answer has. With
   * nothing ticked it counts no methods, and asks for a tick when there is no case either.
   */
  function barText(words, lang, answer) {
    const cases = answer.near.bands.reduce((n, band) => n + band.cases.length, 0);
    if (answer.asked.ticks.length) return say(words, lang, 'mobileBar', { m: answer.allowed.length, c: cases });
    return cases ? say(words, lang, 'mobileBarCases', { c: cases }) : say(words, lang, 'allowedAsk');
  }

  /** A method's title in two parts, when it has a colon near its start: the name, and the rest. */
  function splitTitle(title) {
    const at = title.indexOf(': ');
    return at > 0 && at < 60 ? [title.slice(0, at), title.slice(at + 2)] : [title, ''];
  }

  /** A name as typed, on one line, trimmed and cut. */
  function typedName(text) {
    const line = String(text == null ? '' : text).replace(/\s+/g, ' ').trim();
    return Array.from(line).slice(0, NAME_LENGTH).join('');
  }

  /**
   * What is asked of the catalog, from what is picked: a kind on the list, else a group; the
   * failures and the ticks that are on their lists, in the lists' order.
   */
  function askOf(cat, answers) {
    const picked = isObject(answers) ? answers : {};
    const machine = cat.kindById.has(picked.kind) ? picked.kind : null;
    const group = machine ? null : cat.groupById.has(picked.group) ? picked.group : null;
    const fails = cat.lists.goes_wrong.map((item) => item.id).filter((id) => list(picked.fails).includes(id));
    const ticks = cat.tickOrder.filter((id) => list(picked.ticks).includes(id));
    const other = picked.kind === 'other' && group ? typedName(picked.other) : '';
    return { machine, group, fails, ticks, other };
  }

  /** The whole answer to what is picked. */
  function answerOf(cat, answers) {
    const asked = askOf(cat, answers);
    const near = nearest(cat, asked);
    const cases = nearCases(near);
    return {
      asked,
      picked: Boolean(asked.machine || asked.group || asked.fails.length || asked.ticks.length),
      allowed: allowed(cat, asked.ticks),
      oneShort: oneShort(cat, asked.ticks),
      near,
      nearCases: cases,
      lessons: lessonsOf(cat, cases),
    };
  }

  /** The line that names the machine: its group and its kind, or the name typed for one not listed. */
  function machineLine(cat, answer, name, t) {
    const { asked } = answer;
    if (asked.machine) return `${name.group(answer.near.group)} / ${name.kind(asked.machine)}`;
    if (asked.group && asked.other) return `${name.group(asked.group)} / ${asked.other}`;
    if (asked.group) return name.group(asked.group);
    return t('briefNot');
  }

  /**
   * The text the engineer takes to an assistant: what was picked, the methods the data allows,
   * what more data would open, the nearest cases with their verdicts, the rules they left, each
   * with the case that left it, and the line that asks for each hypothesis before the data. It
   * names no case that is not near, and says so when the near cases are all other machines.
   */
  function brief(cat, answers, lang, words, labels) {
    const t = (key, vars) => say(words, lang, key, vars);
    const name = names(cat, lang, labels);
    const answer = answerOf(cat, answers);
    const { asked } = answer;
    const lines = [t('briefIntro'), ''];
    lines.push(`${t('briefMachine')}: ${machineLine(cat, answer, name, t)}`);
    lines.push(`${t('briefFails')}: ${asked.fails.length ? asked.fails.map(name.fail).join(', ') : t('briefNot')}`);
    lines.push(`${t('briefTicks')}: ${asked.ticks.length ? asked.ticks.map(name.tick).join(', ') : t('briefNot')}`);
    if (answer.allowed.length) {
      lines.push('', t('briefAllowed'));
      for (const method of answer.allowed) lines.push(`- ${name.methodTitle(method)}`);
    }
    if (answer.oneShort.length) {
      lines.push('', t('briefShort'));
      for (const gain of byTick(cat, answer.oneShort).slice(0, FIRST_GAINS)) {
        lines.push(`- ${name.tick(gain.tick)}: ${gain.methods.map((method) => splitTitle(name.methodTitle(method))[0]).join('; ')}`);
      }
    }
    lines.push('', t('briefNear'));
    if (!answer.nearCases.length) lines.push(`- ${t('briefNoNear')}`);
    else if (answer.near.sameGroup === false) lines.push(`- ${t('briefOtherMachines')}`);
    for (const c of answer.nearCases) {
      const verdicts = `${t('hypotheses', { n: c.hypotheses || 0 })}, ${t('supported')} ${c.supported || 0}, ${t('rejected')} ${c.rejected || 0}, ${t('cannot_tell')} ${c.cannot_tell || 0}`;
      lines.push(`- ${c.short || c.id} (${name.kind(c.machine)}): ${verdicts}`);
    }
    if (answer.lessons.rules.length) {
      lines.push('', t('briefLessons'));
      for (const rule of answer.lessons.rules) {
        const from = rule.cases.map((id) => cat.caseById.get(id)).map((c) => `${c.short || c.id} (${name.kind(c.machine)})`);
        lines.push(`- ${name.rule(rule)} (${t('leftBy')}: ${from.join('; ')})`);
      }
    }
    lines.push('', t('briefAsk'), '', `${t('briefSource')}: ${REPOSITORY}`);
    return lines.join('\n');
  }

  /**
   * The address of a new request for a machine, with what was picked filled in. The name typed
   * goes on one line and is cut; when the address would be too long, the failures and the ticks
   * go by their ids, and then not at all.
   */
  function requestLink(cat, answers, lang, words, labels) {
    const t = (key, vars) => say(words, lang, key, vars);
    const name = names(cat, lang, labels);
    const answer = answerOf(cat, answers);
    const { asked } = answer;
    const who = asked.machine ? name.kind(asked.machine) : asked.other || (asked.group ? name.group(asked.group) : '') || t('notListed');
    const picked = (ids, show) => (ids.length ? ids.map(show).join(', ') : t('briefNot'));
    const body = (show) => {
      const lines = [t('requestBody'), '', `- ${t('briefMachine')}: ${machineLine(cat, answer, name, t)}`];
      if (show) lines.push(`- ${t('briefFails')}: ${picked(asked.fails, show.fail)}`, `- ${t('briefTicks')}: ${picked(asked.ticks, show.tick)}`);
      lines.push('', t('requestMore'));
      return lines.join('\n');
    };
    const link = (text) => {
      const url = new URL(`${REPOSITORY}/discussions/new`);
      url.searchParams.set('category', 'ideas');
      url.searchParams.set('title', t('requestTitle', { name: who }));
      url.searchParams.set('body', text);
      return url.toString();
    };
    const byId = { fail: (id) => id, tick: (id) => id };
    const tries = [body(name), body(byId), body(null)].map(link);
    return tries.find((address) => address.length < LINK_LENGTH) || tries[tries.length - 1];
  }

  /**
   * The page's optional setup file: an example to fill in, and where a case is read in full.
   * The example is kept only when every id of it is on the catalog's lists and it has a title in
   * both languages; the address only when it is an https one.
   */
  function readSetup(cat, setup) {
    const out = { example: null, casesAt: null };
    const at = own(setup, 'cases_at');
    if (typeof at === 'string' && /^https:\/\/[^\s"'<>]+$/.test(at)) out.casesAt = at;
    const example = own(setup, 'example');
    const title = own(example, 'title');
    const kind = own(example, 'machine');
    const fails = own(example, 'fails');
    const ticks = own(example, 'ticks');
    const titled = ['en', 'ko'].every((lang) => typeof own(title, lang) === 'string' && own(title, lang).trim());
    const listed =
      cat.kindById.has(kind) &&
      Array.isArray(fails) &&
      fails.every((id) => cat.failById.has(id)) &&
      Array.isArray(ticks) &&
      ticks.length > 0 &&
      ticks.every((id) => cat.tickById.has(id));
    if (titled && listed) {
      out.example = { title: { en: title.en, ko: title.ko }, group: cat.groupOf.get(kind), kind, fails: [...fails], ticks: [...ticks] };
    }
    return out;
  }

  return {
    NEAREST,
    FIRST_GAINS,
    NAME_LENGTH,
    REPOSITORY,
    FILES,
    MAY_BE_EMPTY,
    readCatalog,
    needTicks,
    fits,
    allowed,
    oneShort,
    byTick,
    nearest,
    nearCases,
    lessonsOf,
    label,
    missingLabels,
    names,
    say,
    barText,
    splitTitle,
    askOf,
    answerOf,
    brief,
    requestLink,
    readSetup,
  };
});
