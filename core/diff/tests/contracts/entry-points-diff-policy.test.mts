import { describe, expect, it } from 'vitest';
import { compareFindings } from '../../comparison/test-support/typed-compare.mts';
import {
  graphCheckFindings,
  statedMessage,
} from '../../../../languages/typescript/adapters/test-support/graph-check-findings.mts';
import { configuredAnalyzers } from '../../../../languages/typescript/preset/diff/configured-analyzers.mts';

type Dependency = { readonly resolved: string; readonly dependencyTypes: readonly string[] };
type Module = { readonly source: string; readonly dependencies: readonly Dependency[] };
const packageAnalyzers = configuredAnalyzers({});

describe('entry-point differential adapter', () => {
  it('reports a new public-entry-point bypass separately from an unchanged baseline bypass', () => {
    const comparison = compareFindings({
      baseFindings: bypasses(graph(false)),
      headFindings: bypasses(graph(true)),
    });

    expect(comparison.unchangedFindings).toEqual([
      {
        tool: 'entry-points',
        rule: 'public-alternative-bypass',
        path: 'src/main/alpha/existing.ts',
        identity: 'target:src/main/beta/internal.ts',
        message: 'Import src/main/beta/internal.ts through src/main/beta/index.ts (runtime)',
        classification: 'enforceable',
      },
    ]);
    expect(comparison.newFindings).toEqual([
      {
        tool: 'entry-points',
        rule: 'public-alternative-bypass',
        path: 'src/main/gamma/introduced.ts',
        identity: 'target:src/main/beta/internal.ts',
        message: 'Import src/main/beta/internal.ts through src/main/beta/index.ts (runtime)',
        classification: 'enforceable',
      },
    ]);
    expect(comparison.resolvedFindings).toEqual([]);
  });

  it('keeps one bypass identity when the dependency kind changes', () => {
    const baseFindings = bypasses(graph(false, ['type-only']));
    const headFindings = bypasses(graph(false));
    expect(baseFindings.map(({ message }) => message)).not.toEqual(
      headFindings.map(({ message }) => message),
    );

    const comparison = compareFindings({ baseFindings, headFindings });

    expect(comparison.unchangedFindings).toHaveLength(1);
    expect(comparison.newFindings).toEqual([]);
    expect(comparison.resolvedFindings).toEqual([]);
  });

  it('includes entry-point bypasses in the production differential analyzers', () => {
    expect(
      [...new Set(packageAnalyzers.map(({ name }) => name))].toSorted(
        (a, b) => Number(a > b) - Number(a < b),
      ),
    ).toEqual([
      'coding-standards',
      'coupling',
      'coverage',
      'crap',
      'dead-code',
      'dependency-architecture',
      'duplicates',
      'entry-points',
      'eslint-errors',
      'eslint-lint',
      'eslint-logging',
      'eslint-module-effects',
      'mutation',
      'prettier-format',
      'structure',
      'test-console',
      'test-runtime',
      'typescript-typecheck',
    ]);
  });
});

function bypasses(report: ReturnType<typeof graph>) {
  return graphCheckFindings(report, 'entry-points')
    .filter(({ classification }) => classification === 'enforceable')
    .map((finding) => ({ ...finding, message: statedMessage(finding) }));
}

function graph(includeIntroducedBypass: boolean, types: readonly string[] = []) {
  return {
    modules: [
      module('src/main/alpha/existing.ts', [dependency('src/main/beta/internal.ts', types)]),
      module(
        'src/main/gamma/introduced.ts',
        includeIntroducedBypass ? [dependency('src/main/beta/internal.ts')] : [],
      ),
      module('src/main/beta/index.ts', [dependency('src/main/beta/internal.ts', ['export'])]),
      module('src/main/beta/internal.ts'),
    ],
  };
}

function module(source: string, dependencies: readonly Dependency[] = []): Module {
  return { source, dependencies };
}

function dependency(resolved: string, dependencyTypes: readonly string[] = []): Dependency {
  return { resolved, dependencyTypes };
}
