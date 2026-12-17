import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import { PLACED } from '../spotbugs-placed.mts';
import { engineSpotbugsFindingOf, spotbugsResultOf } from './spotbugs-results.mts';

function resultOf(rule: string, message: string, symbol?: string) {
  return spotbugsResultOf({ file: '/src/p/q/A.java', rule, line: 7, message, symbol });
}

describe('spotbugsResultOf', () => {
  it('writes a returned field the way SpotBugs reports it', () => {
    const result = resultOf(
      'EI_EXPOSE_REP',
      'p.q.A$In.get() may expose internal representation by returning A.date',
    );

    expect(result).toStrictEqual({
      ruleId: 'EI_EXPOSE_REP',
      message: {
        id: 'default',
        text: 'May expose internal representation by returning reference to mutable object',
        arguments: ['p.q.A$In.get()', 'A.date'],
      },
      level: 'note',
      locations: [
        {
          physicalLocation: {
            artifactLocation: { uri: 'p/q/A.java' },
            region: { startLine: 7 },
          },
          logicalLocations: [
            { name: 'A.date', kind: 'member', fullyQualifiedName: 'p.q.A$In.date' },
          ],
        },
      ],
    });
  });

  it('names the class of the method for a field of a class in another package', () => {
    const result = resultOf(
      'MS_EXPOSE_REP',
      'Public static p.q.A.get() may expose internal representation by returning r.B.list',
    );

    expect(result.message.arguments).toStrictEqual(['p.q.A.get()', 'r.B.list']);
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'r.B.list',
      kind: 'member',
      fullyQualifiedName: 'p.q.A.list',
    });
  });

  it('names the stored variable the engine gives and a ? without one', () => {
    const message =
      'new p.q.A(Date) may expose internal representation by storing an externally mutable object into A.d';
    const named = resultOf('EI_EXPOSE_REP2', message, 'new p.q.A(Date)#when');
    const unnamed = resultOf('EI_EXPOSE_REP2', message);

    expect(named.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'when',
      kind: 'variable',
      fullyQualifiedName: 'new p.q.A(Date)#when',
    });
    expect(unnamed.locations[0].logicalLocations[0].fullyQualifiedName).toBe('new p.q.A(Date)#?');
    expect(named.locations[0].physicalLocation.artifactLocation.uri).toBe('p/q/A.java');
  });

  it('writes a static store and a constructor that throws', () => {
    const stored = resultOf(
      'EI_EXPOSE_STATIC_REP2',
      'p.q.A.set(Date) may expose internal static state by storing a mutable object into a static field p.q.A.d',
      'p.q.A.set(Date)#d',
    );
    const thrown = resultOf(
      'CT_CONSTRUCTOR_THROW',
      'Exception thrown in class p.q.A$1 at new p.q.A$1(A, int) will leave the constructor. The object under ' +
        'construction remains partially initialized and may be vulnerable to Finalizer attacks.',
    );

    expect(stored.message.arguments).toStrictEqual(['p.q.A.set(Date)', 'p.q.A.d']);
    expect(thrown.message).toStrictEqual({
      id: 'default',
      text: 'Be wary of letting constructors throw exceptions.',
      arguments: ['p.q.A$1', 'new p.q.A$1(A, int)'],
    });
    expect(thrown.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'new A$1(A, int)',
      kind: 'function',
      fullyQualifiedName: 'new p.q.A$1(A, int)',
    });
  });

  it('places a class of the default package at the source file name', () => {
    const result = spotbugsResultOf({
      file: '/src/A.java',
      rule: 'EI_EXPOSE_REP',
      line: 3,
      message: 'A.get() may expose internal representation by returning A.date',
      symbol: undefined,
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('A.java');
    expect(result.locations[0].logicalLocations[0].fullyQualifiedName).toBe('A.date');
  });

  it.each([
    ['function:p.q.A$In.run(String)', 'function', 'run(String)', 'p/q/A.java'],
    ['function:new p.q.A$In(int)', 'function', 'new A$In(int)', 'p/q/A.java'],
    ['member:p.q.A$In.map', 'member', 'A$In.map', 'p/q/A.java'],
    ['variable:p.q.A.run(Lock)#lock', 'variable', 'lock', 'p/q/A.java'],
    ['function:Top.run()', 'function', 'run()', 'A.java'],
  ])('places %s the way SpotBugs SARIF names it', (symbol, kind, name, uri) => {
    const result = spotbugsResultOf({
      file: '/src/p/q/A.java',
      rule: 'WMI_WRONG_MAP_ITERATOR',
      line: 7,
      message: 'unused',
      symbol,
      priority: 2,
    });
    const qualified = symbol.slice(symbol.indexOf(':') + 1);

    expect(result.level).toBe('note');
    expect(result.message.text).toBe(
      'Inefficient use of keySet iterator instead of entrySet iterator',
    );
    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe(uri);
    expect(result.locations[0].logicalLocations).toStrictEqual([
      { name, kind, fullyQualifiedName: qualified },
    ]);
  });

  it.each([
    ['NP_BOOLEAN_RETURN_NULL', 'function:p.B.isA()', 1, 'warning', 'p.B.isA()'],
    [
      'NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT',
      'variable:p.F.equals(Object)#o',
      1,
      'error',
      'p.F.equals(Object)',
    ],
    [
      'NP_EQUALS_SHOULD_HANDLE_NULL_ARGUMENT',
      'variable:p.E.equals(Object)#o',
      2,
      'warning',
      'p.E.equals(Object)',
    ],
    ['REDOS', 'function:p.B.isA()', 2, 'warning', '([a]+)+'],
    ['REDOS', 'function:p.B.isA()', 3, 'note', '([a]+)+'],
  ])('writes %s as SpotBugs SARIF does', (rule, symbol, priority, level, argument) => {
    const result = spotbugsResultOf({
      file: '/src/p/B.java',
      rule,
      line: 3,
      message: 'unused',
      symbol,
      priority,
      arguments: rule === 'NP_BOOLEAN_RETURN_NULL' ? undefined : [argument],
    });

    expect(result.level).toBe(level);
    expect(result.message.arguments).toStrictEqual([argument]);
  });

  it('writes a dead store to a variable without a name as SpotBugs SARIF does', () => {
    const result = spotbugsResultOf({
      file: '/src/p/R.java',
      rule: 'DLS_DEAD_LOCAL_STORE',
      line: 24,
      message: 'Dead store to $L1 in p.R.a3()',
      symbol: 'variable:p.R.a3()#?',
      priority: 2,
      arguments: ['$L1', 'p.R.a3()'],
    });

    expect(result.level).toBe('note');
    expect(result.message).toStrictEqual({
      id: 'default',
      text: 'Dead store to local variable',
      arguments: ['$L1', 'p.R.a3()'],
    });
    expect(result.locations[0].logicalLocations).toStrictEqual([
      { name: '?', kind: 'variable', fullyQualifiedName: 'p.R.a3()#?' },
    ]);
  });

  it('refuses a placed finding without a place or with a priority it has no level for', () => {
    const finding = { file: '/A.java', rule: 'DCN_NULLPOINTER_EXCEPTION', line: 1, message: '' };

    expect(() => spotbugsResultOf({ ...finding, symbol: undefined, priority: 2 })).toThrow(
      /cannot place/u,
    );
    expect(() => spotbugsResultOf({ ...finding, symbol: 'function:p.A.a()', priority: 3 })).toThrow(
      /cannot place/u,
    );
  });

  it('lists the values the engine gives with the message', () => {
    const finding = {
      file: '/src/p/A.java',
      rule: 'PREDICTABLE_RANDOM',
      line: 5,
      message: '',
      symbol: 'function:p.A.a()',
      priority: 2,
      arguments: ['java.util.Random'],
    };

    expect(spotbugsResultOf(finding).message.arguments).toStrictEqual(['java.util.Random']);
    expect(spotbugsResultOf({ ...finding, arguments: undefined }).message.arguments).toStrictEqual([
      'p.A.a()',
    ]);
    expect(engineSpotbugsFindingOf(finding).arguments).toStrictEqual(['java.util.Random']);
  });

  it('names a lock field under the class of the method that takes the lock', () => {
    const finding = {
      file: '/src/p/K.java',
      rule: 'JLM_JSR166_LOCK_MONITORENTER',
      line: 5,
      message: '',
      symbol: 'member:p.Holder.lk',
      priority: 1,
      arguments: ['java.util.concurrent.locks.ReentrantLock', 'p.K.a(Holder)'],
    };

    const result = spotbugsResultOf(finding);

    expect(result.message.arguments).toStrictEqual(finding.arguments);
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'Holder.lk',
      kind: 'member',
      fullyQualifiedName: 'p.K.lk',
    });
  });

  it('names a field of another package with its package, in the file of the method', () => {
    const result = spotbugsResultOf({
      file: '/src/p/A.java',
      rule: 'NP_ALWAYS_NULL',
      line: 6,
      message: '',
      symbol: 'member:q.Base.prot',
      priority: 1,
      arguments: ['q.Base.prot', 'p.A.b()'],
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('p/A.java');
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'q.Base.prot',
      kind: 'member',
      fullyQualifiedName: 'p.A.prot',
    });
  });

  it('places a possible null dereference of a field under the class of the reading method', () => {
    const result = spotbugsResultOf({
      file: '/src/p/H.java',
      rule: 'NP_NULL_ON_SOME_PATH',
      line: 28,
      message: '',
      symbol: 'member:p.X.nf',
      priority: 2,
      arguments: ['X.nf', 'p.H.h24()'],
    });

    expect([result.level, result.message.text, result.message.arguments]).toStrictEqual([
      'error',
      'Possible null pointer dereference',
      ['X.nf', 'p.H.h24()'],
    ]);
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'X.nf',
      kind: 'member',
      fullyQualifiedName: 'p.H.nf',
    });
  });

  it('names the class in the place where SpotBugs does', () => {
    const finding = {
      file: '/src/p/K.java',
      rule: 'CN_IDIOM_NO_SUPER_CALL',
      line: 5,
      message: '',
      symbol: 'function:p.K.clone()',
      arguments: ['p.K.clone()'],
    };

    const first = spotbugsResultOf({ ...finding, priority: 1 });
    const second = spotbugsResultOf({ ...finding, priority: 2 });

    expect(first.message.arguments).toStrictEqual(['p.K.clone()']);
    expect([first.level, first.locations[0].logicalLocations[0].name]).toStrictEqual([
      'warning',
      'K.clone()',
    ]);
    expect([second.level, second.locations[0].logicalLocations[0].name]).toStrictEqual([
      'note',
      'clone()',
    ]);
    expect(
      engineSpotbugsFindingOf({ ...finding, arguments: ['p.K', 'p.K.clone()'] }).arguments,
    ).toStrictEqual(['p.K', 'p.K.clone()']);
  });

  it('places a finding on the file of the class it names first', () => {
    const result = spotbugsResultOf({
      file: '/src/p/Sub.java',
      rule: 'EQ_DOESNT_OVERRIDE_EQUALS',
      line: 1,
      message: '',
      symbol: 'function:q.Base.equals(Object)',
      priority: 2,
      arguments: ['p.Sub', 'q.Base.equals(Object)'],
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('p/Sub.java');
    expect(result.locations[0].logicalLocations).toStrictEqual([
      {
        name: 'q.Base.equals(Object)',
        kind: 'function',
        fullyQualifiedName: 'q.Base.equals(Object)',
      },
    ]);
  });

  it('drops the package from the name only when the hidden class shares it', () => {
    const finding = {
      file: '/src/p/B.java',
      rule: 'HSM_HIDING_METHOD',
      line: 4,
      message: '',
      priority: 2,
      arguments: ['f()', 'B', 'A'],
    };

    const near = spotbugsResultOf({ ...finding, symbol: 'function:p.B.f()@p.A' });
    const far = spotbugsResultOf({ ...finding, symbol: 'function:p.B.f()@java.lang.Thread' });

    expect(near.level).toBe('error');
    expect(near.locations[0].physicalLocation.artifactLocation.uri).toBe('p/B.java');
    expect(near.locations[0].logicalLocations).toStrictEqual([
      { name: 'B.f()', kind: 'function', fullyQualifiedName: 'p.B.f()' },
    ]);
    expect(far.locations[0].logicalLocations[0].name).toBe('p.B.f()');
  });

  it('leaves out the region of a finding without a line', () => {
    const result = spotbugsResultOf({
      file: '/src/p/A.java',
      rule: 'SE_BAD_FIELD',
      line: 0,
      message: '',
      symbol: 'member:p.A.t',
      priority: 1,
      arguments: ['p.A', 't'],
    });

    expect(result.level).toBe('warning');
    expect(result.locations[0].physicalLocation).toStrictEqual({
      artifactLocation: { uri: 'p/A.java' },
    });
    expect(result.locations[0].logicalLocations[0].name).toBe('A.t');
  });

  it('places a field finding in the directory of the package that holds its line', () => {
    const result = spotbugsResultOf({
      file: '/src/q/C.java',
      rule: 'PA_PUBLIC_PRIMITIVE_ATTRIBUTE',
      line: 4,
      message: '',
      symbol: 'member:p.A.d|q',
      priority: 2,
      arguments: ['p.A.d'],
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('q/C.java');
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'A.d',
      kind: 'member',
      fullyQualifiedName: 'p.A.d',
    });
  });

  it('shows the name the engine gives after an @, in the file of the method it names', () => {
    const result = spotbugsResultOf({
      file: '/src/p/A.java',
      rule: 'RC_REF_COMPARISON_BAD_PRACTICE_BOOLEAN',
      line: 9,
      message: '',
      symbol: 'member:p.A.K|p@q.Q.K',
      priority: 2,
      arguments: ['p.A.m(Boolean)'],
    });

    expect(result.level).toBe('note');
    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('p/A.java');
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'q.Q.K',
      kind: 'member',
      fullyQualifiedName: 'p.A.K',
    });
  });

  it('places a class and a constructor of the default package without a package', () => {
    const finding = {
      file: '/src/A.java',
      rule: 'DCN_NULLPOINTER_EXCEPTION',
      line: 3,
      message: '',
    };
    const placed = spotbugsResultOf({ ...finding, symbol: 'type:A', priority: 2 });
    const thrown = resultOf(
      'CT_CONSTRUCTOR_THROW',
      'Exception thrown in class A at new A() will leave the constructor.',
    );

    expect(placed.locations[0].physicalLocation.artifactLocation.uri).toBe('A.java');
    expect(placed.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'A',
      kind: 'type',
      fullyQualifiedName: 'A',
    });
    expect(thrown.locations[0].logicalLocations[0].name).toBe('new A()');
  });

  it('names a lock field of a class in the default package by its field name', () => {
    const result = spotbugsResultOf({
      file: '/src/K.java',
      rule: 'JLM_JSR166_LOCK_MONITORENTER',
      line: 5,
      message: '',
      symbol: 'member:K.lk',
      priority: 1,
      arguments: ['java.util.concurrent.locks.ReentrantLock', 'K.a()'],
    });

    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'lk',
      kind: 'member',
      fullyQualifiedName: 'K.lk',
    });
  });

  it('falls back to the place for a class finding the engine gives no values for', () => {
    const result = spotbugsResultOf({
      file: '/src/p/A.java',
      rule: 'EQ_DOESNT_OVERRIDE_EQUALS',
      line: 4,
      message: '',
      symbol: 'type:p.A',
      priority: 2,
    });

    expect(result.locations[0].physicalLocation.artifactLocation.uri).toBe('p/A.java');
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'p.A',
      kind: 'type',
      fullyQualifiedName: 'p.A',
    });
  });

  it('refuses a placed finding without a priority', () => {
    const finding = { file: '/A.java', rule: 'DCN_NULLPOINTER_EXCEPTION', line: 1, message: '' };

    expect(() => spotbugsResultOf({ ...finding, symbol: 'function:p.A.a()' })).toThrow(
      /cannot place/u,
    );
  });

  it('writes a loop that concatenates strings at the method, as SpotBugs reports it', () => {
    const method = 'p.q.A.joined(List)';
    const result = spotbugsResultOf({
      file: '/src/p/q/A.java',
      rule: 'SBSC_USE_STRINGBUFFER_CONCATENATION',
      line: 9,
      message: `${method} concatenates strings using + in a loop`,
      symbol: `function:${method}`,
      priority: 2,
      arguments: [method],
    });

    expect(result.level).toBe('note');
    expect(result.message.text).toBe('Method concatenates strings using + in a loop');
    expect(result.locations[0].physicalLocation).toStrictEqual({
      artifactLocation: { uri: 'p/q/A.java' },
      region: { startLine: 9 },
    });
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'joined(List)',
      kind: 'function',
      fullyQualifiedName: method,
    });
  });

  it('reads every pattern the engine reports for nitpicker, so no finding makes it give up', () => {
    const rows = JSON.parse(
      readFileSync(
        new URL('../../../../../engine/tests/expected/spotbugs.json', import.meta.url),
        'utf8',
      ),
    ) as [string, string, number, string][];
    const examples = new Map(rows.map(([, rule, , message]) => [rule, message]));
    const unread = ON_ENGINE.filter((rule) => examples.has(rule) && !(rule in PLACED)).filter(
      (rule) => {
        try {
          resultOf(rule, examples.get(rule) ?? '');
          return false;
        } catch {
          return true;
        }
      },
    );

    expect(examples.has('SBSC_USE_STRINGBUFFER_CONCATENATION')).toBe(true);
    expect(unread).toStrictEqual([]);
  });

  it('refuses a message it cannot read', () => {
    expect(() => resultOf('EI_EXPOSE_REP', 'something else')).toThrow(/cannot read/u);
    expect(() => resultOf('OTHER_PATTERN', 'x')).toThrow(/OTHER_PATTERN/u);
  });

  it('reads a finding row of the engine report', () => {
    expect(
      engineSpotbugsFindingOf({
        file: 'f',
        rule: 'r',
        line: 2,
        column: 1,
        message: 'm',
        symbol: 's',
        priority: 1,
      }),
    ).toStrictEqual({ file: 'f', rule: 'r', line: 2, message: 'm', symbol: 's', priority: 1 });
    expect(engineSpotbugsFindingOf({ file: 'f', rule: 'r', line: 2, message: 'm' }).symbol).toBe(
      undefined,
    );
  });
});
