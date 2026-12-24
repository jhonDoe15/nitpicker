import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-inconsistent-comparator.mts';

const tester = typescriptRuleTester();

function never(code: string) {
  return { code, errors: [{ messageId: 'neverEqual' }] };
}

function asymmetric(code: string) {
  return { code, errors: [{ messageId: 'asymmetric' }] };
}

tester.run('no-inconsistent-comparator', rule, {
  valid: [
    'items.sort((a, b) => b.priority - a.priority);',
    'items.sort((a, b) => a.name.localeCompare(b.name));',
    'items.sort((a, b) => (a.x < b.x ? -1 : a.x > b.x ? 1 : 0));',
    'items.sort((a, b) => { if (a.x < b.x) return -1; if (a.x > b.x) return 1; return 0; });',
    'items.sort((a, b) => (a.x === b.x ? 0 : a.x < b.x ? -1 : 1));',
    'items.sort((a, b) => (a.x < b.x ? -1 : compare(a.y, b.y)));',
    'items.toSorted((a, b) => Number(a.x) - Number(b.x));',
    'items.sort();',
    'items.sort(byName);',
    'function byName(a, b) { return a.n.localeCompare(b.n); } items.sort(byName);',
    'items.sort((a, b) => 1);',
    'items.sort(() => (flag ? 1 : -1));',
    'items.sort((a, b) => { log(a); });',
    'rows.sort((a, b) => (a.v == null ? 1 : b.v == null ? -1 : a.v - b.v) * direction);',
    'rows.sort((a, b) => (a.v == null && b.v == null ? 0 : cmp(a.v, b.v)));',
    'rows.sort((a, b) => (a.v == null || b.v == null ? 0 : a.v - b.v));',
    'rows.sort((a, b) => (a.v == null ? direction : b.v == null ? -direction : a.v - b.v));',
    'rows.sort((a, b) => (a.v == null || a.w == null ? direction : a.v - b.v));',
    'rows.sort((a, b) => (a.v == null || b.v == null ? a.v ?? 1 : a.v - b.v));',
    'rows.sort((a, b, c) => (a.v < b.v ? 1 : -1));',
    'sorter.sort((a, b) => (a.v < b.v ? 1 : -1), extra);',
    'items.sort((a, b) => { const inner = () => 1; return a.v - b.v; });',
    'rows.sort((a, b) => (a.v && b.v ? a.v - b.v : 0));',
    'rows.sort((a, b) => (a.v && b.v ? a.v - b.v : b.v ? 1 : -1));',
    'rows.sort((a, b) => (a.v && a.w ? a.v - b.v : direction));',
    '[...new Set(ids)].sort((a, b) => (a < b ? -1 : 1));',
    'Array.from(versions.keys()).sort((a, b) => (gt(a, b) ? -1 : 1));',
    'Object.keys(table).sort((a, b) => (a < b ? -1 : 1));',
    'Object.entries(data).sort((a, b) => (a[0] < b[0] ? -1 : 1));',
    'Array.from(new Set(ids)).sort((a, b) => (a < b ? -1 : 1));',
  ],
  invalid: [
    asymmetric(
      'rows.sort((a, b) => (a[key] && b[key] ? a[key].localeCompare(b[key]) * direction : direction));',
    ),
    asymmetric('rows.sort((a, b) => (a.v != null && b.v != null ? a.v - b.v : 1));'),
    never('items.sort((a, b) => (a.priority < b.priority ? 1 : -1));'),
    never('items.toSorted((a, b) => (a.x > b.x ? 1 : -1));'),
    never('items.sort(function (a, b) { return a.x > b.x ? 1 : -1; });'),
    never('items.sort((a, b) => { if (a.x < b.x) { return -1; } return 1; });'),
    never(
      'items.sort((a, b) => { if (a.x < b.x) return -1; if (a.x > b.x) return 1; return -1; });',
    ),
    never('function byX(a, b) { return a.x < b.x ? -1 : 1; } items.sort(byX);'),
    never('const byX = (a, b) => (a.x < b.x ? -1 : 1); items.sort(byX);'),
    never('items.sort((a: Item, b: Item) => (a.x < b.x ? -1 : 1) as number);'),
    asymmetric(
      'rows.sort((a, b) => (a.value == null || b.value == null ? direction : compare(a.value, b.value) * direction));',
    ),
    asymmetric('rows.sort((a, b) => (!a.v || !b.v ? 1 : a.v - b.v));'),
    asymmetric(
      'rows.sort((a, b) => { if (a.v === undefined || b.v === null) { return -direction; } return a.v - b.v; });',
    ),
    asymmetric('rows.sort((a, b) => (a.v == null || b.v == null ? -1 : a.v - b.v));'),
    never('items.sort((a, b) => (a.date < b.date ? 1 : -1));'),
    never('Object.entries(data).sort((a, b) => (a[1] < b[1] ? -1 : 1));'),
    never('[...ids].sort((a, b) => (a < b ? -1 : 1));'),
  ],
});

const byOrder = '(a, b) => (a < b ? -1 : 1)';

tester.run('no-inconsistent-comparator sources and branches', rule, {
  valid: [
    `[...new Set(items)].sort(${byOrder});`,
    `Array.from(new Set(items)).sort(${byOrder});`,
    `Object.keys(table).sort(${byOrder});`,
    `Array.from(table.keys()).sort(${byOrder});`,
    'Object.entries(table).sort((a, b) => (a[0] < b[0] ? -1 : 1));',
    'items.sort((a, b) => { if (!a || !b) { return; } return a - b; });',
  ],
  invalid: [
    never(`[first, second].sort(${byOrder});`),
    never(`[...heads, ...tails].sort(${byOrder});`),
    never(`Array.from().sort(${byOrder});`),
    never(`Array.from(items).sort(${byOrder});`),
    never(`items.keys(1).sort(${byOrder});`),
    never(`loadItems().sort(${byOrder});`),
    never(`new Map(pairs).sort(${byOrder});`),
    never('Object.entries(table).sort((a, b) => (a[1] < b[1] ? -1 : 1));'),
    asymmetric(
      'items.sort((a, b) => { if (null === a.v || null === b.v) { return 1; } return a.v - b.v; });',
    ),
    asymmetric('items.sort((a, b) => (undefined !== a && undefined !== b ? a - b : 1));'),
    asymmetric('items.sort((a, b) => { if (!a || !b) { return 1; } else { return a - b; } });'),
  ],
});

function sameBothWays(comparator: string, sorted = 'rows') {
  return {
    code: `${sorted}.sort((a, b) => ${comparator});`,
    errors: [{ messageId: 'sameBothWays' }],
  };
}

tester.run('no-inconsistent-comparator: conditions that hold in both orders', rule, {
  valid: [
    '(a.v < b.v ? -1 : a.v !== b.v ? 1 : 0)',
    '{ if (a.v < b.v) return -1; if (a.v !== b.v) return 1; return 0; }',
    '{ const gap = a.v - b.v; if (gap !== 0) return gap; return 1; }',
    '{ const gap = a.v - b.v; return a.v !== b.v ? gap : 0; }',
    '{ if (a.x < b.x) { log(a); return -1; } return a.x - b.x; }',
    '(a.v !== b.v ? (a.v ? -1 : 1) : a.w - b.w)',
    '(a.id === b.id ? 1 : a.v - b.v)',
    '(a.v !== b.v ? a.v - b.v : 1)',
    '(a.v === b.v ? 0 : a.v - b.v)',
    '(a.v !== b.w ? 1 : a.v - b.v)',
    '(a.a !== b.b ? 1 : a.v - b.v)',
    '(flags.a !== flags.b ? 1 : a.v - b.v)',
    '(a.v.localeCompare(b.v) !== 0 ? a.v.localeCompare(b.v) : a.w - b.w)',
    '(a.tags.some((tag) => b.tags.includes(tag)) ? 1 : 0)',
    '{ if (a.v.isBefore(b.v)) return -1; if (b.v.isBefore(a.v)) return 1; return 0; }',
    '(mode !== other ? 1 : a.v - b.v)',
    '{}',
    '{ log(a); }',
    '{ if (a.v !== b.v) { return; } }',
    '{ if (a.v !== b.v) { log(a); } else { return 0; } }',
  ].map((comparator) => `rows.sort((a, b) => ${comparator});`),
  invalid: [
    sameBothWays('(a.v !== b.v && a.w !== b.w ? 1 : a.v - b.v)'),
    sameBothWays('(a.v !== b.v || a.w !== b.w ? -1 : 0)'),
    sameBothWays('(a.v === b.v ? 0 : 1)'),
    sameBothWays('((a.v !== b.v ? 1 : 0) as number)'),
    sameBothWays('(rank({ a: a.v }) !== rank({ a: b.v }) ? 1 : 0)'),
    sameBothWays('(a.v.includes(b.v) || b.v.includes(a.v) ? 1 : 0)'),
    sameBothWays('(ranks[a] !== ranks[b] ? 1 : 0)'),
    sameBothWays('{ return a.v !== b.v ? 1 : 0; }'),
    sameBothWays('{ const { v } = a; if (a.v !== b.v) return 1; return 0; }'),
    sameBothWays('{ if (a.v === b.v) return 0; return 1; }'),
    sameBothWays('{ if (a.v === b.v) { return 0; } else { return -1; } }'),
  ],
});

tester.run('no-inconsistent-comparator: one missing side against a difference', rule, {
  valid: [
    '(!a.v && b.v ? -1 : a.v - b.v)',
    '(!a.v && b.v ? 1 : b.v - a.v)',
    '(a.v && !b.v ? 1 : a.v - b.v)',
    '(!a.v && b.v ? 1 : a.v && !b.v ? -1 : a.v - b.v)',
    '{ if (!a.v && b.v) return 1; if (a.v && !b.v) return -1; return a.v - b.v; }',
    '(!a.v && b.w ? 1 : a.v - b.v)',
    '(!a.v && b.v ? 1 : a.w - b.w)',
    '(!a.v && b.v && ready ? 1 : a.v - b.v)',
    '(!a.v && !b.v ? 0 : a.v - b.v)',
    '(!a.v && b.v ? 0 : a.v - b.v)',
    '(!a.v && b.v ? direction : a.v - b.v)',
    '(!a.v && b.v ? 1 : compare(a.v, b.v))',
  ].map((comparator) => `rows.sort((a, b) => ${comparator});`),
  invalid: [
    sameBothWays('(!a.v && b.v ? 1 : a.v - b.v)'),
    sameBothWays('(a.v == null && b.v != null ? 1 : a.v - b.v)'),
    sameBothWays('(a.v && !b.v ? -1 : a.v - b.v)'),
    sameBothWays('(!a.v && b.v ? -1 : b.v - a.v)'),
    sameBothWays('{ if (!a.v && b.v) { return 1; } return a.v - b.v; }'),
  ],
});

tester.run('no-inconsistent-comparator: items that are never equal', rule, {
  valid: ['[...new Set(rows)].sort((a, b) => (a !== b ? 1 : 0));'],
  invalid: [sameBothWays('(a !== b ? 1 : 0)')],
});
