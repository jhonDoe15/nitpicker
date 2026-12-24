import {
  REVIEW_TOOL,
  SUSPENDED_UPDATE_RULE,
} from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import type { FileFacts, PropertyFact } from '../../test-support/facts.mts';
import { summary } from '../../test-support/facts.mts';
import type { Loose } from '../../test-support/loose-facts.mts';
import { file, fn, klass, parameter, property } from '../../test-support/loose-facts.mts';
import {
  suspendFun,
  plainFun,
  call,
  read,
  scopes,
  update,
  ledger,
  findingsFor,
} from '../../test-support/suspension-facts.mts';

describe('updates across a suspension in Kotlin', () => {
  it('reports a property updated from a suspend function of its class, with the exception route', () => {
    const findings = findingsFor([ledger()]);

    expect(summary(findings)).toEqual([`${SUSPENDED_UPDATE_RULE} Ledger.total in add 9`]);
    expect(findings[0]?.tool).toBe(REVIEW_TOOL);
    expect(findings[0]?.message).toBe(
      '`total` is updated from a value read before `load()` suspends: another coroutine can change it ' +
        'meanwhile, and this write then overwrites that change. Call `load()` into a local first ' +
        '(`val delta = load()`, then update `total`), or hold one Mutex around the whole read-modify-write ' +
        '(`mutex.withLock { ... }`). If this is intended, add {"rule":"pmd/NonAtomicUpdateAcrossSuspension",' +
        '"paths":["src/main/kotlin/demo/Sample.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each([
    ['this calls', update([call('load', { kind: 'this' })], { viaThis: true })],
    ['a minus assignment', update([call('load')], { operator: '-=' })],
    ['a rewritten read', update([read('total'), call('load')], { operator: '=' })],
    ['a read through this', update([read('total', true), call('load')], { operator: '=' })],
  ])('reports %s', (_name, entry) => {
    expect(findingsFor([ledger({ updates: [entry] })])).toHaveLength(1);
  });

  it('reports a constructor var, a var of an object and a same-file top level var', () => {
    const constructorVar = ledger({
      classes: [
        klass('Ledger', { primaryParameters: [parameter('total', 'Int', { property: 'var' })] }),
      ],
      properties: [],
    });
    const topLevel = ledger({
      properties: [],
      topLevelProperties: [{ name: 'total', var: true, delegated: false }],
    });

    expect(findingsFor([constructorVar])).toHaveLength(1);
    expect(summary(findingsFor([topLevel]))).toEqual([`${SUSPENDED_UPDATE_RULE} total in add 9`]);
  });

  it('follows a receiver by its declared type', () => {
    const repository = fn('fetch', { owner: 'Repository', modifiers: ['suspend'] });
    const entry = update([read('repository'), call('fetch', { kind: 'name', name: 'repository' })]);
    const files = [
      ledger({ updates: [entry], functions: [suspendFun('add')] }),
      file({
        file: 'src/main/kotlin/demo/Repository.kt',
        classes: [klass('Repository')],
        functions: [repository],
      }),
    ];

    expect(findingsFor(files)).toHaveLength(1);
  });

  it('follows a parameter declared as Deferred and an inline async', () => {
    const imports = [{ path: 'kotlinx.coroutines.Deferred', alias: undefined, all: false }];
    const entry = update([call('await', { kind: 'name', name: 'deferred' })]);
    const withParameter = ledger({
      imports,
      updates: [entry],
      functions: [
        suspendFun('add', 'Ledger', { parameters: [parameter('deferred', 'Deferred<Int>')] }),
      ],
    });
    const inline = ledger({
      imports: [{ path: 'kotlinx.coroutines.async', alias: undefined, all: false }],
      updates: [update([call('await', { kind: 'async' })])],
    });

    expect(findingsFor([withParameter])).toHaveLength(1);
    expect(findingsFor([inline])).toHaveLength(1);
  });

  it('follows kotlinx suspend functions only when they are imported', () => {
    const entry = update([call('withContext')]);
    const imported = ledger({
      updates: [entry],
      imports: [{ path: 'kotlinx.coroutines.withContext', alias: undefined, all: false }],
    });
    const star = ledger({
      updates: [entry],
      imports: [{ path: 'kotlinx.coroutines', alias: undefined, all: true }],
    });

    expect(findingsFor([imported])).toHaveLength(1);
    expect(findingsFor([star])).toHaveLength(1);
    expect(findingsFor([ledger({ updates: [entry] })])).toEqual([]);
  });

  it.each([
    ['the value awaited into a local first', update([read('delta')])],
    ['the read after the suspension', update([call('load'), read('total')], { operator: '=' })],
    [
      'a branching assignment',
      update([read('total'), call('load')], { operator: '=', branching: true }),
    ],
    ['a local with the property name', update([call('load')], { locals: ['total'] })],
    [
      'a Mutex around the update',
      update([call('load')], {
        scopes: scopes([{ k: 'lambda', host: 'withLock', qualifier: 'mutex' }]),
      }),
    ],
    ['a call that is not a suspend function', update([call('blocking')])],
    ['a call on an unknown receiver', update([call('value', { kind: 'name', name: 'other' })])],
    ['a call on a complex receiver', update([call('load', { kind: 'other' })])],
  ])('allows %s', (_name, entry) => {
    expect(findingsFor([ledger({ updates: [entry] })])).toEqual([]);
  });

  it.each([
    ['a val property', { properties: [property('total', 'Ledger', { var: false })] }],
    [
      'a delegated property',
      { properties: [property('total', 'Ledger', { var: true, delegated: true })] },
    ],
    ['a function that is not suspend', { functions: [suspendFun('add'), plainFun('load')] }],
    [
      'an overload that is not suspend',
      { functions: [suspendFun('add'), suspendFun('load'), plainFun('load')] },
    ],
    ['an unknown property', { properties: [] }],
  ])('allows %s', (_name, overrides) => {
    expect(findingsFor([ledger(overrides)])).toEqual([]);
  });

  it('leaves a call to a top level suspend function to classes without supertypes', () => {
    const top = suspendFun('loadTotal', '');
    const entry = update([call('loadTotal')]);
    const open = ledger({
      updates: [{ ...entry, scopes: scopes([], ['ViewModel']) }],
      functions: [suspendFun('add'), top],
    });
    const closed = ledger({ updates: [entry], functions: [suspendFun('add'), top] });

    expect(findingsFor([open])).toEqual([]);
    expect(findingsFor([closed])).toHaveLength(1);
  });

  it('allows withPermit only on a semaphore of the class built with one permit', () => {
    const gate = (initializer: string, argument: string, overrides: Loose = {}) =>
      property('gate', 'Ledger', { var: false, initializer, argument, ...overrides });
    const permitted = (qualifier = 'gate') =>
      update([call('load')], {
        scopes: scopes([{ k: 'lambda', host: 'withPermit', qualifier }]),
      });
    const withGate = (declared: PropertyFact, entry = permitted()) =>
      ledger({
        properties: [property('total', 'Ledger', { var: true }), declared],
        updates: [entry],
      });
    const reported = (files: FileFacts[]) => findingsFor(files).map(({ symbol }) => symbol);

    expect(reported([withGate(gate('Semaphore', '1'))])).toEqual([]);
    expect(reported([withGate(gate('Semaphore', '1'), permitted('this.gate'))])).toEqual([]);
    expect(reported([withGate(gate('Semaphore', '2'))])).toEqual(['Ledger.total in add']);
    expect(reported([withGate(gate('Semaphore', 'permits'))])).toEqual(['Ledger.total in add']);
    expect(reported([withGate(gate('Semaphore', '1', { var: true }))])).toEqual([
      'Ledger.total in add',
    ]);
    expect(reported([withGate(gate('Semaphore', '1'), permitted('other'))])).toEqual([
      'Ledger.total in add',
    ]);
  });

  describe('a read saved in a local', () => {
    const local = (name: string, value: unknown[], writes: unknown[] = []) => ({
      local: name,
      value,
      writes,
    });
    const assign = (name: string, operator: string, value: unknown[]) => ({
      assign: name,
      operator,
      value,
      writes: [],
    });
    const statement = (value: unknown[], writes: unknown[] = []) => ({ value, writes });
    const saved = (
      steps: unknown[],
      value = [read('current'), read('delta')],
      overrides: Loose = {},
    ) =>
      update(value, {
        operator: '=',
        locals: ['current', 'delta'],
        properties: ['current', 'delta'],
        steps,
        ...overrides,
      });
    const reported = (entry: Loose) =>
      findingsFor([ledger({ updates: [entry] })]).map(({ symbol, message }) => [
        symbol,
        message.slice(0, message.indexOf(' suspends')),
      ]);
    const stale = [['Ledger.total in add', '`total` is updated from a value read before `load()`']];

    it.each([
      [
        'a val saved before the call',
        [local('current', [read('total')]), local('delta', [call('load')])],
      ],
      [
        'a var accumulated with the call',
        [local('current', [read('total')]), assign('current', '+=', [call('load')])],
      ],
      [
        'a local derived from the saved one',
        [
          local('previous', [read('total', true)]),
          local('current', [read('previous')]),
          statement([call('load')]),
        ],
      ],
    ])('reports %s', (_name, steps) => {
      expect(
        reported(saved(steps, [read('current')], { properties: ['previous', 'current'] })),
      ).toEqual(stale);
    });

    it('reports a read saved before the lock is taken', () => {
      const entry = saved(
        [local('current', [read('total')]), { lock: 'withLock' }],
        [read('current')],
        {
          scopes: scopes([{ k: 'lambda', host: 'withLock', qualifier: 'mutex' }]),
        },
      );
      expect(reported(entry)).toEqual([
        ['Ledger.total in add', '`total` is updated from a value read before `withLock()`'],
      ]);
    });

    it.each([
      [
        'the call before the read',
        [local('delta', [call('load')]), local('current', [read('total')])],
      ],
      ['no suspension between', [local('current', [read('total')]), statement([call('blocking')])]],
      [
        'the local replaced by the call',
        [local('current', [read('total')]), assign('current', '=', [call('load')])],
      ],
      [
        'the local overwritten in a nested statement',
        [local('current', [read('total')]), statement([call('load')], ['current'])],
      ],
      [
        'a saved read of another property',
        [local('current', [read('count')]), statement([call('load')])],
      ],
    ])('allows %s', (_name, steps) => {
      expect(reported(saved(steps, [read('current')]))).toEqual([]);
    });

    it('allows a read saved inside the lock that is still held', () => {
      const entry = saved(
        [{ lock: 'withLock' }, local('current', [read('total')]), local('delta', [call('load')])],
        undefined,
        { scopes: scopes([{ k: 'lambda', host: 'withLock', qualifier: 'mutex' }]) },
      );
      expect(reported(entry)).toEqual([]);
    });
  });

  it('does not let a launched coroutine inherit the lock around it', () => {
    const launched = update([call('load')], {
      scopes: scopes([
        { k: 'lambda', host: 'launch', qualifier: 'scope' },
        { k: 'lambda', host: 'withLock', qualifier: 'mutex' },
      ]),
    });
    expect(findingsFor([ledger({ updates: [launched] })])).toHaveLength(1);
  });

  it('does not count a Mutex built in the function', () => {
    const local = update([call('load')], {
      properties: ['mutex'],
      scopes: scopes([{ k: 'lambda', host: 'withLock', qualifier: 'mutex' }]),
    });
    expect(findingsFor([ledger({ updates: [local] })])).toHaveLength(1);
  });

  it('accepts a one-permit semaphore of the companion object or the file', () => {
    const permitted = update([call('load')], {
      scopes: scopes([{ k: 'lambda', host: 'withPermit', qualifier: 'gate' }]),
    });
    const gate = { name: 'gate', var: false, initializer: 'Semaphore', argument: '1' };
    const companion = ledger({
      classes: [klass('Ledger'), klass('Ledger.Companion', { kind: 'companion' })],
      properties: [
        property('total', 'Ledger', { var: true }),
        property('gate', 'Ledger.Companion', gate),
      ],
      updates: [permitted],
    });
    const topLevel = ledger({ updates: [permitted], topLevelProperties: [gate] });
    const wide = ledger({
      updates: [permitted],
      topLevelProperties: [{ ...gate, argument: '2' }],
    });

    expect(findingsFor([companion])).toEqual([]);
    expect(findingsFor([topLevel])).toEqual([]);
    expect(findingsFor([wide])).toHaveLength(1);
  });
});

describe('updates across a suspension outside the plain class shape', () => {
  const imported = (path: string) => ({ path, alias: undefined, all: false });
  const topTotal = { name: 'total', var: true, delegated: false };
  const topScopes = (extra: Loose[] = []) => [{ k: 'fun', name: 'add' }, ...extra];
  const topLevel = (entry: Loose, overrides: Loose = {}) =>
    ledger({
      classes: [],
      properties: [],
      functions: [suspendFun('add', ''), suspendFun('load', '')],
      updates: [{ ...entry, scopes: topScopes() }],
      topLevelProperties: [topTotal],
      ...overrides,
    });
  const symbols = (declared: FileFacts) => findingsFor([declared]).map(({ symbol }) => symbol);
  const reportedInLedger = ['Ledger.total in add'];
  const awaited = update([call('await', { kind: 'name', name: 'deferred' })]);
  const add = (type: string) =>
    suspendFun('add', 'Ledger', { parameters: [parameter('deferred', type)] });
  const gated = (qualifier: string | undefined) =>
    scopes([{ k: 'lambda', host: 'withPermit', qualifier }]);

  it('reports a top level var updated by a top level function', () => {
    expect(symbols(topLevel(update([call('load')])))).toEqual(['total in add']);
  });

  it('reports a call written without a receiver fact', () => {
    const entry = update([{ k: 'call', name: 'load' }]);

    expect(symbols(ledger({ updates: [entry] }))).toEqual(reportedInLedger);
  });

  it('follows the parameter of a top level function', () => {
    const declared = topLevel(awaited, {
      imports: [imported('kotlinx.coroutines.Deferred')],
      functions: [suspendFun('add', '', { parameters: [parameter('deferred', 'Deferred<Int>')] })],
    });

    expect(symbols(declared)).toEqual(['total in add']);
  });

  it('does not guess the type of a parameter that overloads declare differently', () => {
    const declared = ledger({
      imports: [imported('kotlinx.coroutines.Deferred')],
      updates: [awaited],
      functions: [add('Deferred<Int>'), add('Job')],
    });

    expect(symbols(declared)).toEqual([]);
  });

  it('does not follow a receiver that is a local of the function', () => {
    const entry = { ...awaited, locals: ['deferred'] };

    expect(symbols(ledger({ updates: [entry] }))).toEqual([]);
  });

  it.each([
    ['the Flow import', 'kotlinx.coroutines.flow.Flow'],
    ['another import of the flow package', 'kotlinx.coroutines.flow.map'],
  ])('follows a Flow terminal with %s', (_name, path) => {
    const declared = ledger({
      imports: [imported(path)],
      updates: [update([call('first', { kind: 'name', name: 'deferred' })])],
      functions: [add('Flow<Int>')],
    });

    expect(symbols(declared)).toEqual(reportedInLedger);
  });

  it('treats a class scope without supertypes recorded as having none', () => {
    const entry = update([call('loadTotal')], {
      scopes: [
        { k: 'fun', name: 'add' },
        { k: 'class', name: 'Ledger', qualified: 'Ledger' },
      ],
    });
    const declared = ledger({
      updates: [entry],
      functions: [suspendFun('add'), suspendFun('loadTotal', '')],
    });

    expect(symbols(declared)).toEqual(reportedInLedger);
  });

  it('does not treat a class without a qualified name as the owner of a member', () => {
    const entry = update([call('load')], {
      scopes: [
        { k: 'fun', name: 'add' },
        { k: 'class', name: 'Ledger' },
      ],
    });

    expect(symbols(ledger({ updates: [entry] }))).toEqual([]);
  });

  it('allows a val of the primary constructor', () => {
    const declared = ledger({
      classes: [
        klass('Ledger', { primaryParameters: [parameter('total', 'Int', { property: 'val' })] }),
      ],
      properties: [],
    });

    expect(symbols(declared)).toEqual([]);
  });

  it('allows an unknown target in a file without recorded top level properties', () => {
    const declared = ledger({ properties: [], topLevelProperties: undefined });

    expect(symbols(declared)).toEqual([]);
  });

  it('names the initializer when no function encloses the update', () => {
    const entry = update([call('load')], {
      scopes: [{ k: 'class', name: 'Ledger', qualified: 'Ledger', supers: [] }],
    });

    expect(symbols(ledger({ updates: [entry] }))).toEqual(['Ledger.total in <init>']);
  });

  it.each([
    [
      'a local that was never saved',
      {
        locals: ['current'],
        properties: ['current'],
        steps: [{ local: 'current', value: [read('current'), call('load')], writes: [] }],
      },
    ],
    [
      'a local saved from a value that is not a property',
      {
        locals: ['current', 'other'],
        properties: ['current'],
        steps: [{ local: 'current', value: [read('other'), call('load')], writes: [] }],
      },
    ],
  ])('allows an assignment from %s', (_name, overrides) => {
    const entry = update([read('current')], { operator: '=', ...overrides });

    expect(symbols(ledger({ updates: [entry] }))).toEqual([]);
  });

  it('does not count a withPermit that names no semaphore', () => {
    const entry = update([call('load')], { scopes: gated(undefined) });

    expect(symbols(ledger({ updates: [entry] }))).toEqual(reportedInLedger);
  });

  it('accepts a top level one-permit semaphore around a top level update', () => {
    const gate = { name: 'gate', var: false, initializer: 'Semaphore', argument: '1' };
    const declared = topLevel(update([call('load')]), {
      updates: [
        update([call('load')], {
          scopes: topScopes([{ k: 'lambda', host: 'withPermit', qualifier: 'gate' }]),
        }),
      ],
      topLevelProperties: [topTotal, gate],
    });

    expect(symbols(declared)).toEqual([]);
  });

  it('reports under a semaphore that is declared nowhere', () => {
    const entry = update([call('load')], { scopes: gated('gate') });
    const declared = ledger({ updates: [entry], topLevelProperties: undefined });

    expect(symbols(declared)).toEqual(reportedInLedger);
  });
});
