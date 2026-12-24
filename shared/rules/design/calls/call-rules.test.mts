import { describe, expect, it } from 'vitest';
import { designFacts, designRun, fn, owner, summaries } from '../test-support/design-facts.mts';
import { byText } from '../../../text-order/by-text.mts';
import type { DesignCallable, DesignType } from '../typed/design-types.mts';

type Fields = { readonly [field: string]: unknown };
type CallSpec = {
  readonly target: string;
  readonly receiver?: string;
  readonly cleanup?: true;
  readonly branch?: readonly string[];
};

const api = owner('src/api/orders.ts');
const service = owner('src/orders/service.ts');
const store = owner('src/orders/store.ts');
const params = [
  { name: 'id', type: 'string' },
  { name: 'limit', type: 'number' },
];

function forwarder(module: DesignType, name: string, target: string, extra: Fields = {}) {
  return fn(module, name, {
    params,
    returns: 'Order',
    forward: { target, arguments: [0, 1], returned: true },
    ...extra,
  });
}

function chain(extra: { readonly find?: Fields; readonly get?: Fields } = {}) {
  const load = fn(store, 'load', { params, returns: 'Order' });
  const find = forwarder(service, 'find', load.id, extra.find);
  const get = forwarder(api, 'get', find.id, extra.get);
  return designFacts({ types: [api, service, store], callables: [get, find, load] });
}

describe('forwarding-chain', () => {
  it('reports the head of two forwarding hops into other modules', () => {
    const findings = designRun(chain(), 'forwarding-chain');
    expect(summaries(findings)).toEqual([
      {
        rule: 'forwarding-chain',
        path: 'src/api/orders.ts',
        identity: 'src/api/orders.ts#get>src/orders/service.ts#find>src/orders/store.ts#load',
        classification: 'descriptive',
        line: 2,
      },
    ]);
    expect(findings[0]?.message).toBe(
      'get (src/api/orders.ts) -> find (src/orders/service.ts) -> load (src/orders/store.ts) pass the same parameters in order and return the result unchanged, across 3 modules. Call load directly where get is used, or let a hop own something (a type change, a policy, a dependency) so it hides more than it forwards. If this is intended, add {"rule":"forwarding-chain","paths":["src/api/orders.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each([
    ['an entry hop', { get: { entry: true } }],
    [
      'reordered arguments',
      {
        find: {
          forward: { target: 'src/orders/store.ts#load', arguments: [1, 0], returned: true },
        },
      },
    ],
    ['a changed return type', { find: { returns: 'OrderView' } }],
    ['an untyped parameter', { get: { params: [{ name: 'id' }, params[1]] } }],
    [
      'an any parameter',
      {
        get: { params: [{ name: 'id', type: 'any' }, params[1]] },
        find: { params: [{ name: 'id', type: 'any' }, params[1]] },
      },
    ],
  ])('passes a single hop when the other is %s', (_, extra) => {
    expect(designRun(chain(extra), 'forwarding-chain')).toEqual([]);
  });

  it.each([['a published head', { get: { published: true } }]])('passes %s', (_, extra) => {
    expect(designRun(chain(extra), 'forwarding-chain')).toEqual([]);
  });

  it('passes a head whose module is on the public surface of a published package', () => {
    const facts = chain();
    const types = facts.types.map((type) =>
      type.id === api.id ? { ...type, published: true } : type,
    );
    expect(designRun({ ...facts, types }, 'forwarding-chain')).toEqual([]);
  });

  it('passes a hop into a member that other modules cannot call', () => {
    const facts = chain();
    const load = { ...facts.callables[2], exported: false };
    expect(
      designRun(
        { ...facts, callables: [...facts.callables.slice(0, 2), load] },
        'forwarding-chain',
      ),
    ).toEqual([]);
  });
});

const session = owner('src/db/session.ts', 'Session');
const begin = fn(session, 'begin');
const write = fn(session, 'write');
const commit = fn(session, 'commit');
const rollback = fn(session, 'rollback');
const steps = [begin, write, commit, rollback];

function caller(file: string, name: string, calls: readonly CallSpec[]): DesignCallable {
  return fn(owner(file), name, {
    calls: calls.map((call, line) => ({ receiver: 's', line: line + 3, ...call })),
  });
}

function sessionUsers(callers: readonly DesignCallable[]) {
  return designFacts({
    types: [session, ...callers.map(({ file }) => owner(file))],
    callables: [...steps, ...callers],
  });
}

const sequence = [{ target: begin.id }, { target: write.id }, { target: commit.id }];

describe('caller-protocol', () => {
  it('reports steps that three callers in two modules repeat on one class', () => {
    const facts = sessionUsers([
      caller('src/a/save.ts', 'save', sequence),
      caller('src/a/update.ts', 'update', [...sequence, { target: write.id }]),
      caller('src/b/import.ts', 'load', [
        { target: begin.id },
        { target: write.id },
        { target: rollback.id },
        { target: commit.id },
      ]),
    ]);
    const findings = designRun(facts, 'caller-protocol');
    expect(summaries(findings)).toEqual([
      {
        rule: 'caller-protocol',
        path: 'src/db/session.ts',
        identity: 'src/db/session.ts#Session|begin>write>commit',
        classification: 'descriptive',
        line: 1,
      },
    ]);
  });

  it('reports the longest repeated steps once and keeps a sequence in another order', () => {
    const long = [begin, write, rollback, commit].map(({ id }) => ({ target: id }));
    const reversed = [commit, write, begin].map(({ id }) => ({ target: id }));
    const facts = sessionUsers([
      caller('src/a/one.ts', 'one', long),
      caller('src/a/two.ts', 'two', long),
      caller('src/b/three.ts', 'three', long),
      caller('src/c/four.ts', 'four', reversed),
      caller('src/c/five.ts', 'five', reversed),
      caller('src/d/six.ts', 'six', reversed),
    ]);
    const identities = designRun(facts, 'caller-protocol').map(({ identity }) => identity);
    expect(identities.toSorted(byText)).toEqual([
      'src/db/session.ts#Session|begin>write>rollback>commit',
      'src/db/session.ts#Session|commit>write>begin',
    ]);
  });

  it('keeps shorter steps that more callers repeat than the longer ones', () => {
    const long = [begin, write, rollback, commit].map(({ id }) => ({ target: id }));
    const facts = sessionUsers([
      caller('src/a/one.ts', 'one', long),
      caller('src/a/two.ts', 'two', long),
      caller('src/b/three.ts', 'three', long),
      caller('src/c/four.ts', 'four', sequence),
    ]);
    const identities = designRun(facts, 'caller-protocol').map(({ identity }) => identity);
    expect(identities.toSorted(byText)).toEqual([
      'src/db/session.ts#Session|begin>write>commit',
      'src/db/session.ts#Session|begin>write>rollback>commit',
    ]);
  });

  it('passes steps on a class on the public surface of a published package', () => {
    const facts = sessionUsers([
      caller('src/a/save.ts', 'save', sequence),
      caller('src/a/update.ts', 'update', sequence),
      caller('src/b/import.ts', 'load', sequence),
    ]);
    const types = facts.types.map((type) =>
      type.id === session.id ? { ...type, published: true } : type,
    );
    expect(designRun({ ...facts, types }, 'caller-protocol')).toEqual([]);
  });

  it('passes steps two callers share, and a builder that returns itself', () => {
    const builder = owner('src/db/query.ts', 'Query');
    const chained = ['select', 'where', 'limit'].map((name) =>
      fn(builder, name, { returns: builder.id }),
    );
    const calls = chained.map(({ id }) => ({ target: id }));
    const facts = designFacts({
      types: [session, builder, owner('src/a/save.ts'), owner('src/b/x.ts'), owner('src/c/y.ts')],
      callables: [
        ...steps,
        ...chained,
        caller('src/a/save.ts', 'save', [...sequence, ...calls]),
        caller('src/b/x.ts', 'x', [...sequence, ...calls]),
        caller('src/c/y.ts', 'y', calls),
      ],
    });
    expect(designRun(facts, 'caller-protocol')).toEqual([]);
  });

  const contract = {
    type: 'Session',
    open: ['begin'],
    close: ['commit', 'rollback'],
    steps: ['write'],
  };

  it.each<[string, readonly CallSpec[], string[]]>([
    ['no close on every exit', sequence, ['src/a/save.ts#save|s|unclosed:begin']],
    [
      'a step before open',
      [{ target: write.id }, { target: begin.id }, { target: commit.id, cleanup: true }],
      ['src/a/save.ts#save|s|early:write'],
    ],
    ['no open call', [{ target: write.id }, { target: commit.id, cleanup: true }], []],
    [
      'a step on the other arm of the same conditional',
      [
        { target: write.id, branch: ['0:then'] },
        { target: begin.id, branch: ['0:else'] },
        { target: commit.id, cleanup: true },
      ],
      [],
    ],
    [
      'a step on an arm of another conditional',
      [
        { target: write.id, branch: ['0:then'] },
        { target: begin.id, branch: ['1:else'] },
        { target: commit.id, cleanup: true },
      ],
      ['src/a/save.ts#save|s|early:write'],
    ],
    ['a receiver kept in a field', [{ target: begin.id, receiver: 'this.session' }], []],
    [
      'a close in finally',
      [{ target: begin.id }, { target: write.id }, { target: rollback.id, cleanup: true }],
      [],
    ],
  ])('checks the protocols contract: %s', (_, calls, identities) => {
    const facts = sessionUsers([caller('src/a/save.ts', 'save', calls)]);
    const findings = designRun(facts, 'protocol-contract', { protocols: [contract] });
    expect(findings.map(({ identity, classification }) => [identity, classification])).toEqual(
      identities.map((identity) => [identity, 'enforceable']),
    );
    expect(designRun(facts, 'caller-protocol', { protocols: [contract] })).toEqual([]);
  });

  it('passes a function that opens the resource and returns it', () => {
    const opener = fn(owner('src/a/open.ts'), 'opened', {
      returns: session.id,
      calls: [{ target: begin.id, receiver: 's', line: 3 }],
    });
    const facts = sessionUsers([opener]);
    expect(designRun(facts, 'protocol-contract', { protocols: [contract] })).toEqual([]);
  });
});

describe('protocol-contract across a class hierarchy', () => {
  const resource = owner('src/io/resource.ts', 'Resource');
  const file = owner('src/io/file.ts', 'FileRes', { supertypes: [resource.id] });
  const conn = owner('src/db/conn.ts', 'Conn', { kind: 'interface' });
  const pg = owner('src/db/pg.ts', 'Pg', { supertypes: [conn.id] });
  const user = owner('src/a/use.ts');
  const open = fn(resource, 'open');
  const close = fn(resource, 'close');
  const fileClose = fn(file, 'close');
  const pgOpen = fn(pg, 'open');
  const protocols = [
    { type: 'Resource', open: ['open'], close: ['close'] },
    { type: 'Conn', open: ['open'], close: ['close'] },
  ];

  function run(calls: readonly CallSpec[]) {
    const use = fn(user, 'use', {
      calls: calls.map((call, index) => ({ receiver: 'f', line: 3 + index, ...call })),
    });
    const facts = designFacts({
      types: [resource, file, conn, pg, user],
      callables: [open, close, fileClose, pgOpen, use],
    });
    return designRun(facts, 'protocol-contract', { protocols }).map(({ identity }) => identity);
  }

  it.each<[string, readonly CallSpec[], string[]]>([
    [
      'an override that closes in finally',
      [{ target: open.id }, { target: fileClose.id, cleanup: true }],
      [],
    ],
    ['an override that never closes', [{ target: open.id }], ['src/a/use.ts#use|f|unclosed:open']],
    [
      'a subclass of a contract interface',
      [{ target: pgOpen.id }],
      ['src/a/use.ts#use|f|unclosed:open'],
    ],
  ])('matches the contract of a supertype: %s', (_, calls, identities) => {
    expect(run(calls)).toEqual(identities);
  });
});

const calculator = owner('src/price/calculator.ts', 'Calculator');
const facade = owner('src/price/facade.ts', 'PriceFacade', {
  fields: [{ name: 'calculator', private: true }],
});
const outsider = owner('src/orders/total.ts');
const MEMBERS = ['net', 'gross', 'tax'];

type Wrapper = {
  readonly type?: Fields;
  readonly member?: Fields;
  readonly receiver?: string;
  readonly extra?: readonly DesignCallable[];
  readonly bypass?: true;
};

function wrapped({ type = {}, member = {}, receiver, extra = [], bypass }: Wrapper = {}) {
  const targets = [...MEMBERS, 'audit'].map((name) =>
    fn(calculator, name, { params, returns: 'number' }),
  );
  const forwards = MEMBERS.map((name, index) => {
    const target = targets[index]?.id ?? '';
    return fn(facade, name, {
      params,
      returns: 'number',
      forward: { target, arguments: [0, 1], returned: true },
      calls: [{ target, line: 3, ...(receiver === undefined ? {} : { receiver }) }],
      ...member,
    });
  });
  const around = fn(outsider, 'total', {
    calls: [{ target: targets[0]?.id ?? '', line: 4 }],
  });
  return designFacts({
    types: [calculator, { ...facade, ...type }, outsider],
    callables: [...targets, ...forwards, ...extra, ...(bypass === true ? [around] : [])],
  });
}

describe('pass-through-module', () => {
  const RULE = 'pass-through-module';
  const held = { receiver: 'this.calculator' };
  const reported = [['src/price/facade.ts', 'src/price/facade.ts#PriceFacade']];
  const found = (facts: Parameters<typeof designRun>[0]) =>
    designRun(facts, RULE).map(({ path, identity }) => [path, identity]);

  it('reports a class that forwards everything while a caller goes around it', () => {
    expect(found(wrapped({ ...held, bypass: true }))).toEqual(reported);
  });

  it('counts a forward to a method that answers nothing', () => {
    const facts = wrapped({ ...held, bypass: true });
    const callables = facts.callables.map(({ forward, ...callable }) => ({
      ...callable,
      returns: 'void',
      ...(forward === undefined ? {} : { forward: { ...forward, returned: false } }),
    }));
    expect(found({ ...facts, callables })).toEqual(reported);
  });

  it('passes a surface that no other code goes around', () => {
    expect(found(wrapped(held))).toEqual([]);
  });

  it('passes when the only other caller uses what the wrapper leaves out', () => {
    const around = fn(outsider, 'audit', {
      calls: [{ target: `${calculator.id}.audit`, line: 4 }],
    });
    expect(found(wrapped({ ...held, extra: [] }))).toEqual([]);
    const facts = wrapped(held);
    expect(found({ ...facts, callables: [...facts.callables, around] })).toEqual([]);
  });

  it('passes when only a test goes around it', () => {
    const facts = wrapped({ ...held, bypass: true });
    const modules = facts.modules.map((module) =>
      module.file === outsider.file ? { ...module, role: 'test' } : module,
    );
    expect(found({ ...facts, modules })).toEqual([]);
  });

  it('passes a type that another type extends', () => {
    const facts = wrapped({ ...held, bypass: true });
    const child = owner('src/price/cached.ts', 'Cached', { supertypes: [facade.id] });
    const types = [...facts.types, child];
    const modules = [...facts.modules, { file: child.file, role: 'production' }];
    expect(found({ ...facts, types, modules })).toEqual([]);
  });

  it.each([
    ['it has wiring of its own', { type: { adorned: true } }],
    ['it has a supertype', { type: { supertypes: [calculator.id] } }],
    ['it is published', { type: { published: true } }],
    ['it has a public field', { type: { fields: [{ name: 'rate' }] } }],
    ['a member is a framework entry', { member: { entry: true } }],
    ['a member changes the type', { member: { returns: 'Money' } }],
    ['a member narrows what a generic holds', { member: { generics: 'Array<Net>' } }],
    ['the collaborator is not held', { receiver: 'local' }],
    ['it has another public member', { extra: [fn(facade, 'round', { params })] }],
    ['it has a private member', { extra: [fn(facade, 'evict', { exported: false })] }],
  ] satisfies readonly [string, Wrapper][])('passes when %s', (_, wrapper) => {
    expect(found(wrapped({ ...held, bypass: true, ...wrapper }))).toEqual([]);
  });
});

describe('pass-through-module over modules and repositories', () => {
  const RULE = 'pass-through-module';

  function modules(callers: readonly string[]) {
    const source = owner('src/price/source.ts');
    const alias = owner('src/price/alias.ts');
    const targets = MEMBERS.map((name) => fn(source, name, { params, returns: 'number' }));
    const forwards = MEMBERS.map((name, index) => {
      const target = targets[index]?.id ?? '';
      return fn(alias, name, {
        params,
        returns: 'number',
        forward: { target, arguments: [0, 1], returned: true },
        calls: [{ target, line: 3 }],
      });
    });
    const users = callers.map((called, index) =>
      fn(owner(`src/use/${String(index)}.ts`), 'run', {
        calls: [{ target: `${called}#net`, line: 4 }],
      }),
    );
    const types = [source, alias, ...users.map(({ file }) => owner(file))];
    return designRun(designFacts({ types, callables: [...targets, ...forwards, ...users] }), RULE);
  }

  it('reports a module that others use beside its source', () => {
    expect(modules(['src/price/alias.ts', 'src/price/source.ts'])).toHaveLength(1);
  });

  it('passes a module that nothing imports, which a framework may find by its path', () => {
    expect(modules(['src/price/source.ts'])).toEqual([]);
  });

  it('keeps the layer between a web edge and a repository', () => {
    const repository = owner('src/order/repository.ts', 'OrderRepository');
    const service = owner('src/order/service.ts', 'OrderService');
    const controller = owner('src/order/controller.ts', 'OrderController');
    const job = owner('src/order/job.ts', 'Job');
    const targets = MEMBERS.map((name) => fn(repository, name, { params, returns: 'number' }));
    const forwards = MEMBERS.map((name, index) => {
      const target = targets[index]?.id ?? '';
      return fn(service, name, {
        params,
        returns: 'number',
        forward: { target, arguments: [0, 1], returned: true },
        calls: [{ target, line: 3, receiver: 'this.orders' }],
      });
    });
    const around = fn(job, 'run', { calls: [{ target: targets[0]?.id ?? '', line: 4 }] });
    const through = fn(controller, 'show', {
      calls: [{ target: forwards[0]?.id ?? '', line: 4 }],
    });
    const facts = (callables: readonly DesignCallable[]) =>
      designFacts({
        types: [repository, service, controller, job],
        callables: [...targets, ...forwards, ...callables],
      });
    expect(designRun(facts([around]), RULE)).toHaveLength(1);
    expect(designRun(facts([around, through]), RULE)).toEqual([]);
    const route = fn(owner('src/order/order.controller.ts'), 'list', {
      calls: through.calls,
      owner: undefined,
    });
    expect(designRun(facts([around, route]), RULE)).toEqual([]);
  });
});

describe('a long run of forwarding hops', () => {
  it('stops following it after ten hops', () => {
    const modules = Array.from({ length: 14 }, (_, index) => owner(`src/hop${String(index)}/a.ts`));
    const last = fn(store, 'load', { params, returns: 'Order' });
    const hops = modules.reduceRight<ReturnType<typeof fn>[]>(
      (built, module) => [forwarder(module, 'get', (built[0] ?? last).id), ...built],
      [],
    );
    const facts = designFacts({ types: [...modules, store], callables: [...hops, last] });
    const [finding] = designRun(facts, 'forwarding-chain');

    expect(finding?.identity.split('>')).toHaveLength(11);
  });
});
