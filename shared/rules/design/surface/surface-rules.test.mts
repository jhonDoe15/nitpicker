import { describe, expect, it } from 'vitest';
import { designFacts, designRun, fn, owner, summaries } from '../test-support/design-facts.mts';
import type { DesignCallable } from '../typed/design-types.mts';

type Fields = { readonly [field: string]: unknown };

const UNNAMED_CLUMP =
  'The parameters `city: string`, `street: string`, `weight: number` and `zip: string` travel together through 3 functions: f1 (src/a/bill.ts:2), f0 (src/a/ship.ts:2), f2 (src/b/label.ts:2). Give them one value type that owns their rules and pass that instead. If this is intended, add {"rule":"data-clump","paths":["src/a/bill.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.';

const address = ['street', 'city', 'zip'].map((name) => ({ name, type: 'string' }));

function paramsOf(keys: readonly string[]) {
  return keys.map((key) => {
    const [name = '', type = ''] = key.split(': ');
    return { name, type };
  });
}

function shipping(extra: Fields = {}) {
  const modules = ['src/a/ship.ts', 'src/a/bill.ts', 'src/b/label.ts'].map((file) => owner(file));
  const sites = modules.map((module, index) =>
    fn(module, `f${String(index)}`, {
      params: [...address, { name: 'weight', type: 'number' }],
      ...extra,
    }),
  );
  return designFacts({ types: modules, callables: sites });
}

describe('data-clump', () => {
  it('reports typed parameters that travel together through three exported functions', () => {
    const findings = designRun(shipping(), 'data-clump');
    expect(summaries(findings)).toEqual([
      {
        rule: 'data-clump',
        path: 'src/a/bill.ts',
        identity: 'city: string, street: string, weight: number, zip: string',
        classification: 'descriptive',
        line: 2,
      },
    ]);
    expect(findings[0]?.message).toBe(UNNAMED_CLUMP);
  });

  it('names an existing type that has the fields', () => {
    const facts = shipping();
    const parcel = owner('src/a/parcel.ts', 'Parcel', {
      kind: 'data',
      fields: ['street', 'city', 'zip', 'weight'].map((name) => ({ name })),
    });
    const [finding] = designRun(
      {
        ...facts,
        types: [...facts.types, parcel],
        modules: [...facts.modules, { file: 'src/a/parcel.ts', role: 'production' }],
      },
      'data-clump',
    );
    expect(finding?.message.split('. ')[1]).toBe(
      'Use Parcel, which already has these fields, and pass that instead',
    );
  });

  it('does not name a type that has further fields', () => {
    const facts = shipping();
    const parcel = owner('src/a/parcel.ts', 'Parcel', {
      kind: 'data',
      fields: ['street', 'city', 'zip', 'weight', 'sender'].map((name) => ({ name })),
    });
    const [finding] = designRun(
      {
        ...facts,
        types: [...facts.types, parcel],
        modules: [...facts.modules, { file: 'src/a/parcel.ts', role: 'production' }],
      },
      'data-clump',
    );
    expect(finding?.message).toBe(UNNAMED_CLUMP);
  });

  it.each<[string, Fields]>([
    ['untyped parameters', { params: address.map(({ name }) => ({ name })) }],
    ['entries', { entry: true }],
    ['functions other modules cannot call', { exported: false }],
    ...['number', 'complex', 'UInt', 'float64', 'int32'].map((type): [string, Fields] => [
      `${type} coordinates`,
      { params: ['x', 'y', 'z'].map((name) => ({ name, type })) },
    ]),
    ...[
      ['text: string', 'open: number', 'pair: string'],
      ['code: String', 'start: int', 'end: int'],
      ['source: str', 'start_offset: int', 'quote: str'],
    ].map((keys): [string, Fields] => [
      `the arguments of a text scan: ${keys.join(', ')}`,
      { params: paramsOf(keys) },
    ]),
    ['blank parameters', { params: address.map((param) => ({ ...param, name: '_' })) }],
    ['functions on the public surface of a published package', { published: true }],
  ])('passes %s', (_, extra) => {
    expect(designRun(shipping(extra), 'data-clump')).toEqual([]);
  });

  it.each([
    [['text: string', 'label: string', 'start: number']],
    [['text: string', 'line: number', 'column: number']],
    [['name: string', 'start: number', 'end: number']],
    [['text: string', 'pair: string', 'quote: string']],
    [['text: string', 'start: number', 'end: number', 'owner: Owner']],
  ])('still reports %s', (keys) => {
    expect(designRun(shipping({ params: paramsOf(keys) }), 'data-clump')).toHaveLength(1);
  });
});

const orders = owner('src/orders/orders.ts', 'Orders');
const time = owner('src/time/clock.ts');
const clock = fn(time, 'now');
const works = { calls: [{ target: clock.id, line: 2 }] };
const create = fn(orders, 'create', { ownFields: ['drafts'], ...works });
const cancel = fn(orders, 'cancel', { ownFields: ['drafts'], ...works });
const exportCsv = fn(orders, 'exportCsv', { ownFields: ['format'], ...works });
const exportPdf = fn(orders, 'exportPdf', { ownFields: ['format'], ...works });
const members = [create, cancel, exportCsv, exportPdf];
const usage: readonly (readonly [string, readonly DesignCallable[]])[] = [
  ['src/checkout/buy.ts', [create, cancel]],
  ['src/admin/undo.ts', [cancel]],
  ['src/reports/export.ts', [exportCsv, exportPdf]],
];

function consumers(extra: readonly Fields[] = []) {
  const users = usage.map(([file, used]) =>
    fn(owner(file), 'use', { calls: used.map(({ id }) => ({ target: id, line: 3 })) }),
  );
  return designFacts({
    types: [orders, time, ...users.map(({ file }) => owner(file))],
    callables: [
      clock,
      ...members.map((member, index) => ({ ...member, ...extra[index] })),
      ...users,
    ],
  });
}

describe('disjoint-consumer-groups', () => {
  it('reports a class whose callers split into groups that share nothing inside it', () => {
    const findings = designRun(consumers(), 'disjoint-consumer-groups');
    expect(summaries(findings)).toEqual([
      {
        rule: 'disjoint-consumer-groups',
        path: 'src/orders/orders.ts',
        identity: orders.id,
        classification: 'descriptive',
        line: 1,
      },
    ]);
    expect(findings[0]?.message.split('. ')[0]).toBe(
      'Orders serves 2 separate groups of callers that each use fields of their own: `cancel` and `create` (used by src/admin/undo.ts, src/checkout/buy.ts); `exportCsv` and `exportPdf` (used by src/reports/export.ts)',
    );
  });

  it.each<[string, readonly Fields[]]>([
    ['a shared field', [{ ownFields: ['cache'] }, {}, { ownFields: ['cache'] }, {}]],
    ['a shared helper', [{ calls: [{ target: exportPdf.id, line: 4 }] }, {}, {}, {}]],
    ['a helper used as a value', [{ references: [exportPdf.id] }, {}, {}, {}]],
  ])('passes groups linked by %s', (_, extra) => {
    expect(designRun(consumers(extra), 'disjoint-consumer-groups')).toEqual([]);
  });

  it('keeps the groups that use fields when another group uses none', () => {
    const drafts = { ownFields: ['drafts'] };
    const format = { ownFields: ['format'] };
    const extra = fn(orders, 'trim', works);
    const other = fn(orders, 'pad', works);
    const facts = consumers([drafts, drafts, format, format]);
    const user = fn(owner('src/text/use.ts'), 'use', {
      calls: [extra, other].map(({ id }) => ({ target: id, line: 3 })),
    });
    const [finding] = designRun(
      {
        ...facts,
        types: [...facts.types, owner('src/text/use.ts')],
        callables: [...facts.callables, extra, other, user],
        modules: [...facts.modules, { file: 'src/text/use.ts', role: 'production' }],
      },
      'disjoint-consumer-groups',
    );
    expect(finding?.message).toBe(
      'Orders serves 2 separate groups of callers that each use fields of their own: `cancel` and `create` (used by src/admin/undo.ts, src/checkout/buy.ts); `exportCsv` and `exportPdf` (used by src/reports/export.ts). Each caller still depends on all of Orders; give each group its own smaller module or interface. If this is intended, add {"rule":"disjoint-consumer-groups","paths":["src/orders/orders.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('passes a class where only one group does work, such as settings read in two places', () => {
    const settings = [{}, {}, { calls: [] }, { calls: [] }];
    expect(designRun(consumers(settings), 'disjoint-consumer-groups')).toEqual([]);
  });

  it.each([
    ['lists no call', []],
    ['has no list of calls', undefined],
  ])('passes a group of two when one member %s', (_, calls) => {
    const extra = [{}, {}, {}, { calls }];
    expect(designRun(consumers(extra), 'disjoint-consumer-groups')).toEqual([]);
  });

  it('passes groups of functions that hold no state', () => {
    const stateless = [{ ownFields: [] }, { ownFields: [] }];
    expect(designRun(consumers(stateless), 'disjoint-consumer-groups')).toEqual([]);
  });

  it('passes a module of functions, whatever state its groups hold', () => {
    const facts = consumers();
    const types = facts.types.map((type) =>
      type.id === orders.id ? { ...type, kind: 'module' } : type,
    );
    expect(designRun({ ...facts, types }, 'disjoint-consumer-groups')).toEqual([]);
  });

  it.each<[string, 'callables' | 'types']>([
    ['a callable that passes them as values', 'callables'],
    ['module-level code of another module', 'types'],
  ])('passes groups that %s uses together', (_, list) => {
    const facts = consumers();
    const user =
      list === 'types' ? owner('src/tables/shapes.ts') : fn(owner('src/tables/shapes.ts'), 'run');
    const both = { ...user, references: [create.id, exportCsv.id] };
    const types = [
      ...facts.types,
      ...(list === 'types' ? [both] : [owner('src/tables/shapes.ts')]),
    ];
    const callables = [...facts.callables, ...(list === 'types' ? [] : [both])];
    const modules = [...facts.modules, { file: 'src/tables/shapes.ts', role: 'production' }];
    expect(designRun({ ...facts, modules, types, callables }, 'disjoint-consumer-groups')).toEqual(
      [],
    );
  });

  it('passes an owner on the public surface of a published package', () => {
    const facts = consumers();
    const published = facts.types.map((type) =>
      type.id === orders.id ? { ...type, published: true } : type,
    );
    expect(designRun({ ...facts, types: published }, 'disjoint-consumer-groups')).toEqual([]);
  });
});

describe('refused-member', () => {
  const storage = owner('src/store/storage.ts', 'Storage', { kind: 'interface' });
  const write = fn(storage, 'write');
  const implementer = (name: string, refuses: boolean) => {
    const type = owner(`src/store/${name}.ts`, name, { supertypes: [storage.id] });
    return { type, member: fn(type, 'write', refuses ? { refuses: true } : {}) };
  };
  const run = (implementers: ReturnType<typeof implementer>[], tests: string[] = []) =>
    designRun(
      designFacts({
        types: [storage, ...implementers.map(({ type }) => type)],
        callables: [write, ...implementers.map(({ member }) => member)],
        tests,
      }),
      'refused-member',
    );

  it('reports a member that two implementations only refuse, on the interface', () => {
    const findings = run([implementer('Archive', true), implementer('Snapshot', true)]);

    expect(findings.map(({ path }) => path)).toEqual([storage.file]);
  });

  it('passes a refusal that takes more than the interface declares', () => {
    const wider = [implementer('Archive', true), implementer('Snapshot', true)].map((entry) => ({
      ...entry,
      member: { ...entry.member, params: [{ name: 'key', type: 'string' }] },
    }));

    expect(run(wider)).toEqual([]);
  });

  it('passes a member that one implementation refuses', () => {
    expect(run([implementer('Archive', true), implementer('Memory', false)])).toEqual([]);
  });

  it('does not count a test double', () => {
    const implementers = [implementer('Archive', true), implementer('Fake', true)];

    expect(run(implementers, ['src/store/Fake.ts'])).toEqual([]);
  });

  it('counts classes, not the overloads one class refuses', () => {
    const archive = implementer('Archive', true);
    const overload = { ...archive.member, id: `${archive.member.id}(number)` };
    const facts = designFacts({
      types: [storage, archive.type],
      callables: [write, archive.member, overload],
    });

    expect(designRun(facts, 'refused-member')).toEqual([]);
  });

  it('passes a refusal that a subclass overrides', () => {
    const bases = [implementer('Archive', true), implementer('Snapshot', true)];
    const supertypes = bases.slice(0, 1).map(({ type }) => type.id);
    const child = owner('src/store/Child.ts', 'Child', { supertypes });
    const facts = designFacts({
      types: [storage, child, ...bases.map(({ type }) => type)],
      callables: [write, fn(child, 'write'), ...bases.map(({ member }) => member)],
    });

    expect(designRun(facts, 'refused-member')).toEqual([]);
  });

  it('passes a member of a base class, which is not an interface', () => {
    const refusing = [implementer('Archive', true), implementer('Snapshot', true)];
    const facts = designFacts({
      types: [{ ...storage, kind: 'class' }, ...refusing.map(({ type }) => type)],
      callables: [write, ...refusing.map(({ member }) => member)],
    });

    expect(designRun(facts, 'refused-member')).toEqual([]);
  });
});
