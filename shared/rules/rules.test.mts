import { describe, expect, it } from 'vitest';
import { evaluateBaselineExpansions } from './baseline-expansion.mts';
import { computeCoupling, evaluateCoupling } from './coupling/coupling.mts';
import { declarationLine, nameFreeHash, testsFailOnBase } from './finding-parts.mts';
import { evaluateStructure } from './structure.mts';
import { evaluateTestRuntime } from './test-runtime/evaluate.mts';
import { fieldOf, type Fields } from '../values/readers.mts';
import { byRule } from '../test-support/findings-by-rule.mts';

function near(value: number): unknown {
  return expect.closeTo(value, 4);
}

describe('structure rule on neutral function metrics', () => {
  const fn = (overrides: Fields = {}) => ({
    file: 'src/A.java',
    name: 'run',
    start: 10,
    end: 90,
    lines: 80,
    statements: 5,
    maxControlNesting: 1,
    parameters: 1,
    ...overrides,
  });

  const enforced = (overrides: Fields) =>
    evaluateStructure({ functions: [fn({ lines: 10, ...overrides })] }, 'structure')
      .filter((finding) => finding.classification === 'enforceable')
      .map((finding) => finding.rule);

  it('fails a metric above its limit and keeps the others descriptive', () => {
    const findings = evaluateStructure({ functions: [fn()] }, 'structure');
    const violations = findings.filter((finding) => finding.classification === 'enforceable');
    expect(
      violations.map(({ rule, path, message, symbol, location }) => ({
        rule,
        path,
        message,
        symbol,
        location,
      })),
    ).toEqual([
      {
        rule: 'function-lines-limit',
        path: 'src/A.java',
        message:
          'run has 80 lines; limit is 50. If this is intended, add {"rule":"function-lines-limit","paths":["src/A.java"],"function":"run","reason":"..."} to "exceptions" in nitpicker.config.json.',
        symbol: 'run',
        location: { line: 10 },
      },
    ]);
    expect(
      byRule(findings, 'function-structure').map((finding) =>
        fieldOf(fieldOf(finding, 'metric'), 'name'),
      ),
    ).toEqual(['lines', 'statements', 'maxControlNesting', 'parameters']);
  });

  it('names the exception entry in the failure and in the worse message', () => {
    const [finding] = evaluateStructure({ functions: [fn({ lines: 51 })] }, 'structure').filter(
      (candidate) => candidate.classification === 'enforceable',
    );
    const route =
      'If this is intended, add {"rule":"function-lines-limit","paths":["src/A.java"],"function":"run","reason":"..."} to "exceptions" in nitpicker.config.json.';
    expect(finding?.message).toBe(`run has 51 lines; limit is 50. ${route}`);
    expect(fieldOf(fieldOf(finding, 'ratchet'), 'worseMessage')).toBe(
      `run grew from {base} to 51 lines (limit 50). Put new code in a new function. ${route}`,
    );
  });

  it('does not fail a metric exactly at its limit', () => {
    const findings = evaluateStructure(
      { functions: [fn({ lines: 50, statements: 15, maxControlNesting: 2, parameters: 3 })] },
      'structure',
    );
    expect(findings.some((finding) => finding.classification === 'enforceable')).toBe(false);
  });

  it('does not fail the parameters of an override, whose signature the supertype fixes', () => {
    expect(enforced({ parameters: 4, override: true })).toEqual([]);
    expect(enforced({ parameters: 4 })).toEqual(['function-parameters-limit']);
    expect(enforced({ parameters: 4, override: true, lines: 60 })).toEqual([
      'function-lines-limit',
    ]);
  });

  it('does not fail the parameters of a query spelled by the method name', () => {
    expect(enforced({ parameters: 4, declaration: true, derivedQuery: true })).toEqual([]);
    expect(enforced({ parameters: 4, declaration: true })).toEqual(['function-parameters-limit']);
  });

  it('checks nothing but the parameters of a method without a body', () => {
    expect(enforced({ parameters: 1, declaration: true, lines: 60 })).toEqual([]);
  });

  it('does not fail the parameters of a handler whose parameters are all framework-bound', () => {
    expect(enforced({ parameters: 4, boundParameters: true })).toEqual([]);
    expect(enforced({ parameters: 4, boundParameters: false })).toEqual([
      'function-parameters-limit',
    ]);
    expect(enforced({ parameters: 4, boundParameters: true, lines: 60 })).toEqual([
      'function-lines-limit',
    ]);
  });

  it('fails a cyclomatic complexity above 15 and not one at it', () => {
    const route =
      'If this is intended, add {"rule":"function-complexity-limit","paths":["src/A.java"],"function":"run","reason":"..."} to "exceptions" in nitpicker.config.json.';
    const failures = (complexity: number) =>
      evaluateStructure({ functions: [fn({ lines: 10, complexity })] }, 'structure').filter(
        (finding) => finding.classification === 'enforceable',
      );
    const [finding] = failures(16);

    expect(failures(15)).toEqual([]);
    expect(finding?.rule).toBe('function-complexity-limit');
    expect(finding?.message).toBe(
      `run has cyclomatic complexity 16; limit is 15. Move each group of branches into a function named for the decision it makes, or replace a branch chain with a lookup. ${route}`,
    );
    expect(fieldOf(fieldOf(finding, 'ratchet'), 'worseMessage')).toBe(
      `run complexity grew from {base} to 16 (limit 15). Put the new branches in a new function. ${route}`,
    );
    expect(fieldOf(fieldOf(finding, 'ratchet'), 'heldMessage')).toBe(
      'run: complexity 16 (limit 15), allowed because base was {base}; any increase fails.',
    );
  });

  it('identifies repeated names by occurrence and keys the violation on the source hash', () => {
    const [first, second] = evaluateStructure(
      {
        functions: [fn({ parameters: 9, sourceHash: 'a' }), fn({ parameters: 9, sourceHash: 'b' })],
      },
      'structure',
    ).filter(
      (finding) => finding.classification === 'enforceable' && finding.rule.includes('param'),
    );
    expect(first?.identity).toBe('function:run:occurrence:1:source:a');
    expect(second?.identity).toBe('function:run:occurrence:2:source:b');
  });

  it('numbers a violation among the entries of the same name and source over the limit when asked to, so no other entry renames it', () => {
    const violations = (functions: readonly Fields[]) =>
      evaluateStructure({ functions }, 'structure')
        .filter((finding) => finding.rule === 'function-control-nesting-limit')
        .map((finding) => [finding.identity, fieldOf(fieldOf(finding, 'ratchet'), 'key')]);
    const nested = (sourceHash: string) =>
      fn({ name: 'Box.<init>', maxControlNesting: 3, numberedAmongSameSource: true, sourceHash });
    const quiet = (sourceHash: string) =>
      fn({ name: 'Box.<init>', maxControlNesting: 1, numberedAmongSameSource: true, sourceHash });
    const legacy = [
      [
        'function:Box.<init>:occurrence:1:source:a',
        'function:Box.<init>:occurrence:1:maxControlNesting',
      ],
    ];

    expect(violations([nested('a')])).toEqual(legacy);
    expect(violations([quiet('q'), nested('a')])).toEqual(legacy);
    expect(violations([quiet('q'), quiet('r'), nested('a'), quiet('s')])).toEqual(legacy);
    expect(violations([nested('b'), nested('a')])).toEqual([
      [
        'function:Box.<init>:occurrence:1:source:b',
        'function:Box.<init>:occurrence:1:maxControlNesting',
      ],
      ...legacy,
    ]);
    expect(violations([nested('a'), nested('a')])).toEqual([
      ...legacy,
      [
        'function:Box.<init>:occurrence:2:source:a',
        'function:Box.<init>:occurrence:2:maxControlNesting',
      ],
    ]);
  });

  it('reports summary, distributions and class metrics as descriptive', () => {
    const findings = evaluateStructure(
      {
        summary: { functions: 2 },
        distributions: { lines: { p90: 12 } },
        classes: [{ file: 'src/A.java', name: 'A', start: 1, end: 5, methods: 3 }],
      },
      'structure',
    );
    expect(findings.map((finding) => [finding.rule, finding.identity])).toEqual([
      ['structure', 'summary:functions'],
      ['distribution', 'lines:p90'],
      ['class-structure', 'class:A:occurrence:1:methods'],
    ]);
  });
});

describe('coupling rule on neutral module and package metrics', () => {
  it('emits module and package metrics and one failure per stability violation', () => {
    const findings = evaluateCoupling(
      {
        summary: { modules: 2 },
        modules: [{ file: 'a/A.java', fanIn: 1, fanOut: 2, instability: 0.5 }],
        packages: [{ name: 'a', modules: 1, instability: 0.2, cohesion: { internalEdges: 0 } }],
        stabilityDirection: [{ source: 'a', target: 'b', delta: 0.4 }],
      },
      'coupling',
    );
    expect(byRule(findings, 'module-coupling').map((finding) => finding.identity)).toEqual([
      'module:fanIn',
      'module:fanOut',
      'module:instability',
    ]);
    expect(byRule(findings, 'package-coupling').map((finding) => finding.identity)).toEqual([
      'package:a:modules',
      'package:a:instability',
      'package:a:internalEdges',
    ]);
    expect(byRule(findings, 'stability-direction')).toEqual([
      {
        tool: 'coupling',
        rule: 'stability-direction',
        path: 'a',
        identity: 'package-edge:a->b',
        message: 'a depends on less stable package b',
        classification: 'enforceable',
      },
    ]);
    const metric = byRule(findings, 'stability-direction-metric')[0]?.['metric'];
    expect(fieldOf(metric, 'name')).toBe('instabilityDelta');
    expect(fieldOf(metric, 'value')).toBeCloseTo(0.4, 10);
  });

  it('accepts an empty report', () => {
    expect(evaluateCoupling({}, 'coupling')).toEqual([]);
  });
});

describe('test-runtime rule on neutral findings', () => {
  it('fails each finding by test path and counts categories', () => {
    const findings = evaluateTestRuntime(
      {
        summary: { tests: 3, categories: { 'no-production-runtime': 1 } },
        findings: [
          { test: 'test/AT.java', category: 'no-production-runtime', sourceHash: 'h1' },
          { test: 'test/BT.java', category: 'type-only-production-dependency' },
        ],
      },
      'test-runtime',
    );
    expect(byRule(findings, 'category-count')[0]?.['metric']).toEqual({
      name: 'no-production-runtime',
      value: 1,
    });
    const failures = findings.filter((finding) => finding.classification === 'enforceable');
    const [{ rule, path, identity, message } = {}] = failures;
    expect({ rule, path, identity, message }).toEqual({
      rule: 'no-production-runtime',
      path: 'test/AT.java',
      identity: 'test:test/AT.java:source:h1',
      message:
        'Test runs no production code: nothing it imports or references, directly or through test helpers, is production code. Test the production code it is about, or delete the test',
    });
    expect(failures[1]?.identity).toMatch(/^test:test\/BT\.java:source:[0-9a-f]{24}$/);
  });
});

describe('baseline-expansion rule on neutral sites', () => {
  const site = { file: 'src/a.ts', rule: 'any', source: 'x as any', count: 1 };

  it('fails a raised or new allowance and ignores equal or lower ones', () => {
    const raised = evaluateBaselineExpansions([site], [{ ...site, count: 3 }], 'cs');
    expect(
      raised.map(({ rule, path, message, classification }) => ({
        rule,
        path,
        message,
        classification,
      })),
    ).toEqual([
      {
        rule: 'baseline-expansion',
        path: 'src/a.ts',
        message: 'Legacy allowance increased from 1 to 3 for any',
        classification: 'enforceable',
      },
    ]);
    expect(evaluateBaselineExpansions([], [site], 'cs')[0]?.message).toBe(
      'Legacy allowance increased from 0 to 1 for any',
    );
    expect(evaluateBaselineExpansions([{ ...site, count: 2 }], [site], 'cs')).toEqual([]);
  });

  it('rejects malformed sites and counts', () => {
    expect(() => evaluateBaselineExpansions([], [{ file: 'a' }], 'cs')).toThrow(TypeError);
    expect(() => evaluateBaselineExpansions([], [{ ...site, count: 0 }], 'cs')).toThrow(TypeError);
  });
});

describe('coupling metrics on a neutral dependency graph', () => {
  const modules = ['core/a', 'core/b', 'ui/x', 'util/u'];
  const edges = [
    { source: 'ui/x', target: 'core/a', kind: 'runtime' },
    { source: 'core/a', target: 'core/b', kind: 'runtime' },
    { source: 'core/b', target: 'util/u', kind: 'runtime' },
    { source: 'core/a', target: 'ui/x', kind: 'type-only' },
    { source: 'ui/x', target: 'util/u', kind: 'runtime' },
  ];
  const packageOf = (module: string): string => module.split('/')[0] ?? '';

  it('computes fan-in, fan-out and instability per module and per package', () => {
    const result = computeCoupling({ modules, edges, packageOf });
    const core = result.modules.find((entry) => entry.module === 'core/a');
    expect(core?.instability).toBeCloseTo(0.6667, 10);
    expect(core).toEqual({
      module: 'core/a',
      package: 'core',
      fanIn: 1,
      fanOut: 2,
      totalCoupling: 3,
      instability: core?.instability,
    });
    expect(result.packages.map((entry) => entry.name)).toEqual(['core', 'ui', 'util']);
    const [{ name, modules: size, cohesion } = {}] = result.packages;
    expect({ name, size, cohesion }).toEqual({
      name: 'core',
      size: 2,
      cohesion: {
        internalEdges: 1,
        edgeDensity: near(0.5),
        connectedComponents: 1,
        largestComponentShare: 1,
      },
    });
  });

  it('adds runtime-only variants only on request', () => {
    expect(computeCoupling({ modules, edges, packageOf }).modules[0]).not.toHaveProperty(
      'runtimeFanIn',
    );
    const runtime = computeCoupling({ modules, edges, packageOf, runtime: true });
    const entry = runtime.modules.find(({ module }) => module === 'core/a');
    expect([entry?.runtimeFanIn, entry?.runtimeFanOut, entry?.runtimeInstability]).toEqual([
      1,
      1,
      near(0.5),
    ]);
  });

  it('lists a package pair whose source is less stable than its target once', () => {
    const violatingModules = ['x/p', 'y/q', 'z/r', 's/a', 'v/b', 'v/d', 'w/c'];
    const runtime = (source: string, target: string) => ({ source, target, kind: 'runtime' });
    const result = computeCoupling({
      modules: violatingModules,
      edges: [
        runtime('x/p', 's/a'),
        runtime('y/q', 's/a'),
        runtime('z/r', 's/a'),
        runtime('s/a', 'v/b'),
        runtime('s/a', 'v/d'),
        runtime('v/b', 'w/c'),
        runtime('v/d', 'w/c'),
      ],
      packageOf,
    });
    const unit = (name: string, files: readonly string[]) => ({
      unit: `package ${name}`,
      folders: [name],
      files,
      count: files.length,
    });
    expect(result.stabilityDirection).toEqual([
      {
        source: 's',
        target: 'v',
        sourceInstability: near(0.4),
        targetInstability: near(0.5),
        delta: near(0.1),
        cause: {
          folders: ['s'],
          units: [
            unit('v', ['v/b', 'v/d']),
            unit('w', ['w/c']),
            unit('x', ['x/p']),
            unit('y', ['y/q']),
            unit('z', ['z/r']),
          ],
        },
      },
    ]);
  });

  it('reports no instability for an isolated module and handles an empty graph', () => {
    const lone = computeCoupling({ modules: ['a/x'], edges: [], packageOf });
    expect(lone.modules[0]?.instability).toBeUndefined();
    expect(lone.packages[0]?.cohesion.edgeDensity).toBeUndefined();
    expect(computeCoupling({ modules: [], edges: [], packageOf })).toEqual({
      modules: [],
      packages: [],
      stabilityDirection: [],
    });
  });
});

describe('finding parts', () => {
  it('lists at most five failing tests and counts the rest', () => {
    const tests = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];

    expect(testsFailOnBase(tests.slice(0, 2), ' of x')).toBe(
      'Tests fail on the base of x:\n  a\n  b',
    );
    expect(testsFailOnBase(tests)).toBe(
      'Tests fail on the base:\n  a\n  b\n  c\n  d\n  e\n  and 2 more',
    );
  });

  it('hashes a text the same whatever the name inside it, and any text without a name', () => {
    expect(nameFreeHash('function foo() { return foo; }', 'foo')).toBe(
      nameFreeHash('function bar() { return bar; }', 'bar'),
    );
    expect(nameFreeHash('a b', '...')).not.toBe(nameFreeHash('a c', '...'));
  });

  it('takes the first line that is neither blank nor an annotation', () => {
    expect(declarationLine('\n  @Override\n\n  void run() {\n}')).toBe('void run() {');
    expect(declarationLine('@A\n  \n@B')).toBe('');
  });
});
