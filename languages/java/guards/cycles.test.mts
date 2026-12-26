import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport } from '../../../core/diff/comparison/finding-schema.mts';
import type { Finding } from '../../../shared/values/findings.mts';
import { cycleFindings, cyclicComponents } from './cycles.mts';
import type { CycleEdge, CycleFeatures } from './typed/cycle-types.mts';

function packageOf(name: string): string {
  return name.slice(0, name.lastIndexOf('.'));
}

function fileOf(name: string): string {
  return `src/main/java/${name.replaceAll('.', '/')}.java`;
}

function edge(source: string, target: string): CycleEdge {
  return { source, target };
}

function next(nodes: readonly string[], index: number): string {
  return nodes[(index + 1) % nodes.length] ?? '';
}

function findings(modules: string[], edges: CycleEdge[]): Finding[] {
  return cycleFindings({ modules, edges, packageOf, fileOf }, 'coupling');
}

function identities(result: Finding[]): string[] {
  return result.map((finding) => finding.identity);
}

describe('cyclicComponents', () => {
  it('finds the members of a loop, not the nodes that only lead into it', () => {
    const components = cyclicComponents(
      ['a', 'b', 'c', 'd'],
      [edge('a', 'b'), edge('b', 'c'), edge('c', 'b'), edge('c', 'd')],
    );

    expect(components).toEqual([['b', 'c']]);
  });

  it('keeps two separate loops apart and sorts them', () => {
    const components = cyclicComponents(
      ['p', 'q', 'a', 'b'],
      [edge('q', 'p'), edge('p', 'q'), edge('b', 'a'), edge('a', 'b')],
    );

    expect(components).toEqual([
      ['a', 'b'],
      ['p', 'q'],
    ]);
  });

  it('leaves out a node between two loops that belongs to neither', () => {
    const components = cyclicComponents(
      ['a', 'b', 'm', 'x', 'y'],
      [
        edge('a', 'b'),
        edge('b', 'a'),
        edge('b', 'm'),
        edge('m', 'x'),
        edge('x', 'y'),
        edge('y', 'x'),
      ],
    );

    expect(components).toEqual([
      ['a', 'b'],
      ['x', 'y'],
    ]);
  });

  it('reports one component for a long ring', () => {
    const nodes = ['n1', 'n2', 'n3', 'n4', 'n5'];
    const ring = nodes.map((node, index) => edge(node, next(nodes, index)));

    expect(cyclicComponents(nodes, ring)).toEqual([nodes]);
  });

  it('handles a graph without loops', () => {
    expect(cyclicComponents(['a', 'b', 'c'], [edge('a', 'b'), edge('b', 'c')])).toEqual([]);
  });

  it('finds a ring of twenty thousand nodes', () => {
    const nodes = Array.from({ length: 20_000 }, (_, index) => `n${String(index)}`);
    const chain = nodes.map((node, index) => edge(node, nodes[(index + 1) % nodes.length] ?? ''));

    expect(cyclicComponents(nodes, chain).map((component) => component.length)).toEqual([20_000]);
  });
});

describe('cycleFindings', () => {
  const modules = ['app.a.Alpha', 'app.b.Beta', 'app.b.Gamma', 'app.c.Leaf'];
  const loop = [edge('app.a.Alpha', 'app.b.Beta'), edge('app.b.Beta', 'app.a.Alpha')];

  it('reports each package of a cycle once', () => {
    const result = findings(modules, [...loop, edge('app.b.Gamma', 'app.c.Leaf')]);

    expect(result).toEqual([
      {
        tool: 'coupling',
        rule: 'package-cycle',
        path: 'src/main/java/app/a/Alpha.java',
        identity: 'cycle:app.a',
        classification: 'enforceable',
        message:
          'Package app.a is in a dependency cycle with app.b. ' +
          'Move the shared types down into one of them, or invert one dependency behind an interface.',
      },
      {
        tool: 'coupling',
        rule: 'package-cycle',
        path: 'src/main/java/app/b/Beta.java',
        identity: 'cycle:app.b',
        classification: 'enforceable',
        message:
          'Package app.b is in a dependency cycle with app.a. ' +
          'Move the shared types down into one of them, or invert one dependency behind an interface.',
      },
    ]);
    expect(() => parseAnalyzerReport({ findings: result }, 'java')).not.toThrow();
  });

  it('is quiet for a class loop inside one package, a layered graph and outside classes', () => {
    const result = findings(modules, [
      edge('app.b.Beta', 'app.b.Gamma'),
      edge('app.b.Gamma', 'app.b.Beta'),
      edge('app.a.Alpha', 'app.b.Beta'),
      edge('app.b.Beta', 'app.c.Leaf'),
      edge('app.c.Leaf', 'org.other.Library'),
    ]);

    expect(result).toEqual([]);
  });

  it('keeps the identity of each member when the cycle grows or shrinks', () => {
    const grown = findings(modules, [
      ...loop,
      edge('app.b.Beta', 'app.c.Leaf'),
      edge('app.c.Leaf', 'app.a.Alpha'),
    ]);

    expect(identities(findings(modules, [...loop].reverse()))).toEqual(
      identities(findings(modules, loop)),
    );
    expect(identities(grown)).toEqual(['cycle:app.a', 'cycle:app.b', 'cycle:app.c']);
  });

  it('lists five other members and counts the rest', () => {
    const many = Array.from({ length: 8 }, (_, index) => `app.p${String(index)}.C`);
    const ring = many.map((name, index) => edge(name, next(many, index)));

    const [first] = findings(many, ring);

    expect(first?.message).toBe(
      'Package app.p0 is in a dependency cycle with app.p1, app.p2, app.p3, app.p4, app.p5 and 2 more. ' +
        'Move the shared types down into one of them, or invert one dependency behind an interface.',
    );
  });
});

describe('package cycles next to feature cycles', () => {
  const folderOf = (file: string): string => file.slice(0, file.lastIndexOf('/'));
  const modules = ['app.a.Alpha', 'app.b.Beta', 'app.b.Gamma'];
  const loop = [edge('app.a.Alpha', 'app.b.Beta'), edge('app.b.Beta', 'app.a.Alpha')];
  const featureCycle = {
    features: ['src/main/java/app/a', 'src/main/java/app/b'],
    edges: loop.map(({ source, target }) => ({ from: fileOf(source), to: fileOf(target) })),
  };
  const withFeatures = (edges: CycleEdge[], features: Partial<CycleFeatures>): Finding[] =>
    cycleFindings({ modules, edges, packageOf, fileOf }, 'coupling', {
      explainedCycles: [],
      featureOf: folderOf,
      generatedFiles: new Set(),
      ...features,
    });

  it('leaves a cycle of two features to feature-cycle', () => {
    expect(withFeatures(loop, { explainedCycles: [featureCycle] })).toEqual([]);
  });

  it('still reports the cycle when other edges close it as well', () => {
    const result = withFeatures([...loop, edge('app.b.Gamma', 'app.a.Alpha')], {
      explainedCycles: [{ ...featureCycle, edges: featureCycle.edges.slice(1) }],
    });

    expect(identities(result)).toEqual(['cycle:app.a', 'cycle:app.b']);
  });

  it('leaves out classes a generator wrote', () => {
    const result = withFeatures(loop, {
      featureOf: () => undefined,
      generatedFiles: new Set([fileOf('app.b.Beta')]),
    });

    expect(result).toEqual([]);
  });
});

describe('the file a cycle is reported at', () => {
  const modules = ['a.First', 'a.Second', 'b.Only'];
  const edges = [edge('a.First', 'b.Only'), edge('b.Only', 'a.Second')];

  it.each([
    [
      ['a.Second', 'b.Only'],
      ['a/Second', 'b/Only'],
    ],
    [[], ['a/First', 'b/Only']],
  ])('is one that exists when %j have a file', (existing, expected) => {
    const result = cycleFindings(
      { modules, edges, packageOf, fileOf, hasFile: (name) => existing.includes(name) },
      'coupling',
    );

    expect(result.map(({ path }) => path)).toEqual(
      expected.map((name) => `src/main/java/${name}.java`),
    );
  });
});
