import { describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf, listOf } from '../../../../../shared/values/readers.mts';
import { analyzesLikeEngine, withEngineAnalysis } from './analyze-modules.mts';
import { graphIndex } from './graph-index.mts';
import type { Fields } from './matchers/rule-patterns.mts';
import { randomCase } from './test-support/random-graphs.mts';

type Call = (...args: unknown[]) => unknown;

const CRUISER = new URL('../', import.meta.resolve('dependency-cruiser'));
const SEEDS = Array.from({ length: 400 }, (_, index) => index + 1);
const LOCAL_IMPORT = ['local', 'import'];

async function cruiserDefault(relative: string): Promise<Call> {
  const imported: unknown = await import(new URL(relative, CRUISER).href);
  const member = fieldOf(imported, 'default');

  if (typeof member !== 'function') {
    throw new TypeError(`dependency-cruiser ${relative} has no default export`);
  }

  return (...args) => {
    const result: unknown = Reflect.apply(member, undefined, args);

    return result;
  };
}

const original = await cruiserDefault('analyze/analyze-modules.mjs');
const normalizeRuleSet = await cruiserDefault('main/rule-set/normalize.mjs');
const analyze = withEngineAnalysis(() => {
  throw new Error('the engine analysis handed back');
}, {});

function both(modules: Fields[], options: Fields): { actual: unknown; expected: unknown } {
  const expectedOptions = structuredClone(options);
  const actualOptions = structuredClone(options);
  const expected: unknown = JSON.parse(
    JSON.stringify([original(structuredClone(modules), expectedOptions), expectedOptions]),
  );
  const actual: unknown = JSON.parse(
    JSON.stringify([analyze(structuredClone(modules), actualOptions), actualOptions]),
  );

  return { actual, expected };
}

function module(source: string, targets: readonly string[], extra: Fields = {}): Fields {
  return {
    source,
    dependencies: targets.map((resolved) => ({
      module: `./${resolved}`,
      resolved,
      dependencyTypes: LOCAL_IMPORT,
    })),
    ...extra,
  };
}

function analyzedModule(result: unknown, index: number): Fields {
  return fieldsOf(listOf(listOf(result)[0])[index]);
}

describe('rule analysis without dependency-cruiser', () => {
  it('reports the same cycle path dependency-cruiser finds', () => {
    const modules = [
      module('src/a.ts', ['src/b.ts', 'src/c.ts']),
      module('src/b.ts', ['src/c.ts', 'src/d.ts']),
      module('src/c.ts', ['src/a.ts']),
      module('src/d.ts', ['src/b.ts', 'src/e.ts']),
      module('src/e.ts', []),
    ];
    const ruleSet = normalizeRuleSet({
      forbidden: [{ name: 'no-cycles', severity: 'error', from: {}, to: { circular: true } }],
    });
    const { actual, expected } = both(modules, { ruleSet, validate: true });
    const [toB] = listOf(analyzedModule(actual, 0)['dependencies']);

    expect(actual).toEqual(expected);
    expect(fieldOf(toB, 'cycle')).toEqual([
      { name: 'src/b.ts', dependencyTypes: LOCAL_IMPORT },
      { name: 'src/c.ts', dependencyTypes: LOCAL_IMPORT },
      { name: 'src/a.ts', dependencyTypes: LOCAL_IMPORT },
    ]);
  });

  it('reports the same path to a module reached through others', () => {
    const modules = [
      module('src/domain/a.ts', ['src/shared/b.ts']),
      module('src/shared/b.ts', ['src/shared/c.ts', 'fs']),
      module('src/shared/c.ts', ['fs']),
      module('fs', [], { coreModule: true }),
    ];
    const ruleSet = normalizeRuleSet({
      forbidden: [
        {
          name: 'no-io',
          severity: 'error',
          from: { path: '^src/domain/' },
          to: { path: '^fs$', reachable: true },
        },
      ],
    });
    const { actual, expected } = both(modules, { ruleSet, validate: true });

    expect(actual).toEqual(expected);
    expect(analyzedModule(actual, 0)['reaches']).toEqual([
      {
        asDefinedInRule: 'no-io',
        modules: [
          {
            source: 'fs',
            via: [
              { name: 'src/shared/b.ts', dependencyTypes: LOCAL_IMPORT },
              { name: 'src/shared/c.ts', dependencyTypes: LOCAL_IMPORT },
              { name: 'fs', dependencyTypes: LOCAL_IMPORT },
            ],
          },
        ],
      },
    ]);
  });

  it.each(SEEDS)('matches dependency-cruiser on random graph and rule set %i', (seed) => {
    const { modules, ruleSet, skipAnalysisNotInRules } = randomCase(seed);
    const options = { ruleSet: normalizeRuleSet(ruleSet), validate: true, skipAnalysisNotInRules };
    const { actual, expected } = both(modules, options);

    expect(actual).toEqual(expected);
  });

  it('hands graphs it does not cover back to dependency-cruiser', () => {
    const handedBack = withEngineAnalysis(() => ['original'], {});

    expect(handedBack([module('src/a.ts', ['src/gone.ts'])], { validate: false })).toEqual([
      'original',
    ]);
    expect(handedBack([module('src/a.ts', [], { instability: 0 })], { validate: false })).toEqual([
      'original',
    ]);
  });

  it('keeps dependency-cruiser for metrics, focus, known violations and the switch', () => {
    expect(analyzesLikeEngine({ validate: true, ruleSet: {} }, {})).toBe(true);
    expect(analyzesLikeEngine({ metrics: true }, {})).toBe(false);
    expect(analyzesLikeEngine({ focus: { path: 'src' } }, {})).toBe(false);
    expect(analyzesLikeEngine({ knownViolations: [] }, {})).toBe(false);
    expect(analyzesLikeEngine({ validate: true }, {})).toBe(false);
    expect(analyzesLikeEngine({}, { NITPICKER_IMPORT_GRAPH_ENGINE: 'off' })).toBe(false);
    expect(analyzesLikeEngine({}, { NITPICKER_ENGINE: 'off' })).toBe(false);
  });

  it('does not validate when validation is off', () => {
    const [analyzed] = listOf(analyze([module('src/a.ts', [])], { validate: false }));

    expect(fieldOf(analyzed, 'valid')).toBe(true);
  });

  it('hands every graph back when the options ask for what the engine analysis lacks', () => {
    const handedBack = withEngineAnalysis(() => ['original'], {});

    expect(handedBack([module('src/a.ts', [])], { metrics: true })).toEqual(['original']);
  });

  it('refuses a dependency that is not an object', () => {
    const broken = { dependencies: [7] };

    expect(() => analyze([broken], { validate: false })).toThrow(
      'Dependency of undefined is not an object',
    );
  });
});

describe('reachability rules written by hand', () => {
  const modules = [module('src/a.ts', ['src/b.ts']), module('src/b.ts', [])];
  const reachableTo = { reachable: true };

  function analyzed(rule: Fields): unknown {
    return analyze(structuredClone(modules), { ruleSet: { forbidden: [rule] }, validate: false });
  }

  it('matches nothing for a reachable rule that restricts no source', () => {
    const result = analyzed({
      name: 'no-source',
      severity: 'error',
      to: { path: '^src/b', ...reachableTo },
    });

    expect(listOf(result).map((entry) => fieldOf(entry, 'reaches'))).toEqual([
      undefined,
      undefined,
    ]);
  });

  it('reads a path given as an expression when it looks for capturing groups', () => {
    const result = analyzed({
      name: 'by-expression',
      severity: 'error',
      from: { path: '^src/a' },
      to: { path: /^src\/b/, reachable: false },
    });

    expect(fieldOf(listOf(result)[1], 'reachable')).toEqual([
      { value: true, asDefinedInRule: 'by-expression', matchedFrom: 'src/a.ts' },
    ]);
  });
});

describe('the graph index', () => {
  const cycle = [
    { source: 'a', dependencies: [{ resolved: 'b' }] },
    { source: 'b', dependencies: [{ resolved: 'a' }] },
  ];

  it('names the steps of a cycle even when a dependency has no types', () => {
    expect(graphIndex(cycle).getCycle('a', 'b')).toEqual([
      { name: 'b', dependencyTypes: [] },
      { name: 'a', dependencyTypes: [] },
    ]);
  });

  it('finds no path from a module that is not in the graph', () => {
    const index = graphIndex([{ source: 'a', dependencies: [{ resolved: 'x' }] }]);

    expect(index.hasEveryTarget()).toBe(false);
    expect(index.getPath('x', 'x')).toEqual([]);
  });

  it('lets the last module of a source decide its dependencies', () => {
    const index = graphIndex([
      { source: 'a', dependencies: [{ resolved: 'b' }] },
      ...cycle.slice(1),
      { source: 'a' },
    ]);

    expect(index.getCycle('b', 'a')).toEqual([]);
  });
});
