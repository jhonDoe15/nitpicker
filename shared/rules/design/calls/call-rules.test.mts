import { describe, expect, it } from 'vitest';
import { designFacts, designRun, fn, owner, summaries } from '../test-support/design-facts.mts';
import { byText } from '../../../text-order/by-text.mts';
import type { DesignCallable, DesignType } from '../typed/design-types.mts';

type Fields = { readonly [field: string]: unknown };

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
