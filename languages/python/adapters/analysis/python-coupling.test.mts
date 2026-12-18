import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scanImports } from './python-coupling.mts';
import {
  analyzePythonCoupling,
  importEdges,
  readCouplingFindings,
} from './typed/coupling-views.mts';
import { JSON_NULL } from './typed/json-null.mts';
import type {
  ImportsByFile,
  JsonNull,
  ImportStatement,
  PythonModule,
} from './typed/python-graph-types.mts';
import { libraryProject } from '../../../../shared/rules/stability/test-support/library-project.mts';
import { libraryModules } from './test-support/library-modules.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot: scratchRoot } = useGitFixtures();

function temporaryRoot(): string {
  return scratchRoot('nitpicker-python-coupling-');
}

const module = (name: string, { isPackage = false } = {}): PythonModule => ({
  module: name,
  file: `src/${name.replaceAll('.', '/')}${isPackage ? '/__init__' : ''}.py`,
  isPackage,
});
const absolute = (moduleName: string, ...names: string[]): ImportStatement => ({
  level: 0,
  module: moduleName,
  names,
});
const plain = (...names: string[]): ImportStatement => ({ level: 0, module: JSON_NULL, names });
const relative = (
  level: number,
  moduleName: string | JsonNull,
  ...names: string[]
): ImportStatement => ({
  level,
  module: moduleName,
  names,
});

function edgesOf(
  modules: readonly PythonModule[],
  importer: string,
  ...statements: ImportStatement[]
) {
  const source = modules.find((entry) => entry.module === importer);
  return importEdges(modules, { [source?.file ?? '']: statements });
}

describe('resolving imports to modules', () => {
  const modules = [
    module('app', { isPackage: true }),
    module('app.core'),
    module('app.sub', { isPackage: true }),
    module('app.sub.leaf'),
    module('app.sub.other'),
  ];

  it('links the longest known module of a plain import', () => {
    expect(edgesOf(modules, 'app.core', plain('app.sub.leaf.Thing', 'os.path', 'app.sub'))).toEqual(
      [
        { source: 'app.core', target: 'app.sub.leaf', kind: 'runtime' },
        { source: 'app.core', target: 'app.sub', kind: 'runtime' },
      ],
    );
  });

  it('links a submodule imported from its package and the package for any other name', () => {
    expect(
      edgesOf(modules, 'app.core', absolute('app.sub', 'leaf', 'helper'), absolute('app', '*')),
    ).toEqual([
      { source: 'app.core', target: 'app.sub.leaf', kind: 'runtime' },
      { source: 'app.core', target: 'app.sub', kind: 'runtime' },
      { source: 'app.core', target: 'app', kind: 'runtime' },
    ]);
  });

  it('ignores imports of modules outside the analyzed sources', () => {
    expect(
      edgesOf(modules, 'app.core', absolute('os', 'path'), absolute('__future__', 'annotations')),
    ).toEqual([]);
  });

  it('resolves relative imports from the package of a module', () => {
    expect(
      edgesOf(
        modules,
        'app.sub.leaf',
        relative(1, JSON_NULL, 'other'),
        relative(1, 'other', 'Thing'),
        relative(2, 'core', 'run'),
        relative(2, JSON_NULL, 'core'),
        relative(1, JSON_NULL, 'missing'),
      ),
    ).toEqual([
      { source: 'app.sub.leaf', target: 'app.sub.other', kind: 'runtime' },
      { source: 'app.sub.leaf', target: 'app.sub.other', kind: 'runtime' },
      { source: 'app.sub.leaf', target: 'app.core', kind: 'runtime' },
      { source: 'app.sub.leaf', target: 'app.core', kind: 'runtime' },
      { source: 'app.sub.leaf', target: 'app.sub', kind: 'runtime' },
    ]);
  });

  it('resolves relative imports of a package from the package itself', () => {
    expect(
      edgesOf(modules, 'app.sub', relative(1, 'leaf', 'Thing'), relative(2, JSON_NULL, 'core')),
    ).toEqual([
      { source: 'app.sub', target: 'app.sub.leaf', kind: 'runtime' },
      { source: 'app.sub', target: 'app.core', kind: 'runtime' },
    ]);
  });

  it('drops a relative import that climbs above the top-level package', () => {
    expect(edgesOf(modules, 'app.core', relative(3, 'x', 'y'))).toEqual([]);
  });

  it('resolves a relative import in a top-level module', () => {
    const flat = [module('script'), module('helpers')];

    expect(edgesOf(flat, 'script', relative(1, JSON_NULL, 'helpers'))).toEqual([
      { source: 'script', target: 'helpers', kind: 'runtime' },
    ]);
  });

  it('marks the edges of imports under if TYPE_CHECKING as type-only', () => {
    expect(
      edgesOf(
        modules,
        'app.core',
        { ...absolute('app.sub', 'leaf'), typeOnly: true },
        { ...plain('app.sub.other'), typeOnly: false },
        absolute('app', '*'),
      ),
    ).toEqual([
      { source: 'app.core', target: 'app.sub.leaf', kind: 'type-only' },
      { source: 'app.core', target: 'app.sub.other', kind: 'runtime' },
      { source: 'app.core', target: 'app', kind: 'runtime' },
    ]);
  });

  it('treats a module the scan could not read as importing nothing', () => {
    expect(importEdges(modules, {})).toEqual([]);
  });
});

describe('analyzing the import graph', () => {
  const modules = [
    module('app', { isPackage: true }),
    module('app.cli'),
    module('app.domain', { isPackage: true }),
    module('app.domain.rules'),
    module('app.infra', { isPackage: true }),
    module('app.infra.db'),
    module('script'),
  ];
  const imports = {
    'src/app/cli.py': [absolute('app.domain', 'rules')],
    'src/app/domain/rules.py': [absolute('app.infra', 'db')],
    'src/script.py': [plain('app.cli')],
  };

  it('groups modules by package and reports file-level metrics', () => {
    const report = analyzePythonCoupling({ modules, imports });

    expect(report.summary).toEqual({ modules: 7, dependencies: 3, packages: 4 });
    expect(report.packages.map(({ name }) => name)).toEqual([
      '(root)',
      'app',
      'app.domain',
      'app.infra',
    ]);
    const rules = report.modules.find(({ file }) => file === 'src/app/domain/rules.py');
    expect(rules?.['instability']).toBeCloseTo(0.5, 10);
    expect(rules).toEqual({
      file: 'src/app/domain/rules.py',
      fanIn: 1,
      fanOut: 1,
      totalCoupling: 2,
      instability: rules?.['instability'],
    });
  });

  it('flags a stable package that depends on a less stable one', () => {
    const report = analyzePythonCoupling({
      modules: [
        module('base', { isPackage: true }),
        module('base.core'),
        module('feature', { isPackage: true }),
        module('feature.a'),
        module('feature.b'),
        module('other', { isPackage: true }),
        module('other.o'),
      ],
      imports: {
        'src/feature/a.py': [absolute('base', 'core')],
        'src/feature/b.py': [absolute('base', 'core')],
        'src/base/core.py': [absolute('other', 'o')],
        'src/other/o.py': [absolute('feature', 'a')],
      },
    });

    expect(report.stabilityDirection.map(({ source, target }) => `${source}>${target}`)).toEqual([
      'base>other',
    ]);
  });

  describe('imports under if TYPE_CHECKING', () => {
    const inversion = [
      module('base', { isPackage: true }),
      module('base.core'),
      module('feature', { isPackage: true }),
      module('feature.a'),
      module('feature.b'),
      module('other', { isPackage: true }),
      module('other.o'),
    ];
    const importsWith = (...baseImports: ImportStatement[]): ImportsByFile => ({
      'src/feature/a.py': [absolute('base', 'core')],
      'src/feature/b.py': [absolute('base', 'core')],
      'src/base/core.py': baseImports,
      'src/other/o.py': [absolute('feature', 'a')],
    });
    const typeOnly: ImportStatement = { ...absolute('other', 'o'), typeOnly: true };
    const stabilityEdges = (imports: ImportsByFile): string[] =>
      analyzePythonCoupling({ modules: inversion, imports }).stabilityDirection.map(
        ({ source, target }) => `${source}>${target}`,
      );

    it('does not make the stability rule see a dependency only the type checker needs', () => {
      expect(stabilityEdges(importsWith(typeOnly))).toEqual([]);
    });

    it('still flags the dependency when the same module is also imported at run time', () => {
      expect(stabilityEdges(importsWith(typeOnly, absolute('other', 'o')))).toEqual(['base>other']);
    });

    it('keeps the type-only dependency in the report-only metrics', () => {
      const withTypeOnly = analyzePythonCoupling({
        modules: inversion,
        imports: importsWith(typeOnly),
      });
      const without = analyzePythonCoupling({ modules: inversion, imports: importsWith() });

      expect(withTypeOnly.summary.dependencies).toBe(without.summary.dependencies + 1);
      const core = withTypeOnly.modules.find(({ file }) => file === 'src/base/core.py');
      expect(core?.['instability']).toBeCloseTo(0.3333, 10);
      expect(core).toEqual({
        file: 'src/base/core.py',
        fanIn: 2,
        fanOut: 1,
        totalCoupling: 3,
        instability: core?.['instability'],
      });
    });

    it('reports no enforceable finding', () => {
      const reportRoot = temporaryRoot();
      writeFileSync(
        path.join(reportRoot, 'imports.json'),
        JSON.stringify({ modules: inversion, imports: importsWith(typeOnly) }),
      );

      expect(
        readCouplingFindings(reportRoot).filter(
          ({ classification }) => classification === 'enforceable',
        ),
      ).toEqual([]);
    });
  });

  it('reports a stability inversion on the source package with the way out', () => {
    const reportRoot = temporaryRoot();
    writeFileSync(
      path.join(reportRoot, 'imports.json'),
      JSON.stringify({
        modules: [
          module('base', { isPackage: true }),
          module('base.core'),
          module('feature'),
          module('feature.a'),
          module('feature.b'),
          module('other', { isPackage: true }),
          module('other.o'),
        ],
        imports: {
          'src/feature/a.py': [absolute('base', 'core')],
          'src/feature/b.py': [absolute('base', 'core')],
          'src/base/core.py': [absolute('other', 'o')],
          'src/other/o.py': [absolute('feature', 'a')],
        },
      }),
    );

    const [finding, ...others] = readCouplingFindings(reportRoot).filter(
      ({ classification }) => classification === 'enforceable',
    );

    expect(others).toEqual([]);
    expect(finding).toEqual({
      tool: 'coupling',
      rule: 'stability-direction',
      path: 'src/base/__init__.py',
      identity: 'package-edge:base->other',
      message:
        'base depends on less stable package other. Depend on an abstraction in a more stable package instead.',
      classification: 'enforceable',
      cause: {
        folders: ['src/base'],
        units: [
          {
            unit: 'package feature',
            folders: ['src/feature'],
            files: ['src/feature/a.py', 'src/feature/b.py'],
            count: 2,
          },
          {
            unit: 'package other',
            folders: ['src/other'],
            files: ['src/other/__init__.py', 'src/other/o.py'],
            count: 2,
          },
        ],
      },
    });
  });

  it('puts a package without an __init__ on its first file', () => {
    const reportRoot = temporaryRoot();
    writeFileSync(
      path.join(reportRoot, 'imports.json'),
      JSON.stringify({
        modules: [
          module('base.zeta'),
          module('base.alpha'),
          module('feature.a'),
          module('feature.b'),
          module('other.o'),
        ],
        imports: {
          'src/feature/a.py': [absolute('base', 'alpha')],
          'src/feature/b.py': [absolute('base', 'alpha')],
          'src/base/zeta.py': [absolute('other', 'o')],
          'src/other/o.py': [absolute('feature', 'a')],
        },
      }),
    );

    expect(
      readCouplingFindings(reportRoot)
        .filter(({ rule }) => rule === 'stability-direction')
        .map(({ path: file }) => file),
    ).toEqual(['src/base/alpha.py']);
  });

  it('reports findings against the coupling tool', () => {
    const reportRoot = temporaryRoot();
    writeFileSync(path.join(reportRoot, 'imports.json'), JSON.stringify({ modules, imports }));

    const findings = readCouplingFindings(reportRoot);

    expect(new Set(findings.map(({ tool }) => tool))).toEqual(new Set(['coupling']));
    expect(findings.filter(({ classification }) => classification === 'enforceable')).toEqual([]);
    expect(findings.filter(({ identity }) => identity === 'package:app.domain:fanOut')).toEqual([
      {
        tool: 'coupling',
        rule: 'package-coupling',
        path: '.',
        identity: 'package:app.domain:fanOut',
        message: 'fanOut for package app.domain',
        classification: 'descriptive',
        metric: { name: 'fanOut', value: 1 },
      },
    ]);
  });
});

describe('a feature that reuses three others through their __init__.py', () => {
  const { features, uses } = libraryProject({ withFines: true });
  const graph = libraryModules(features, uses);

  it('passes stability direction: each feature is one unit and its facade edges stay inside', () => {
    expect(analyzePythonCoupling(graph).stabilityDirection).toEqual([]);
  });

  it('reports each facade edge, members on an untouched file, when the layout has no features', () => {
    const reportRoot = temporaryRoot();
    writeFileSync(path.join(reportRoot, 'imports.json'), JSON.stringify(graph));

    const findings = readCouplingFindings(reportRoot, { layout: { featureRoots: [] } });

    expect(
      findings
        .filter(({ classification }) => classification === 'enforceable')
        .map(({ path: file, identity }) => `${file} ${identity}`),
    ).toEqual(
      ['members', 'catalog', 'loans', 'fines'].map(
        (name) =>
          `src/app/features/${name}/__init__.py package-edge:app.features.${name}->app.features.${name}.adapters`,
      ),
    );
  });

  it.each([
    [
      ['shared', 'members:face'],
      'src/app/shared/__init__.py',
      'package app.shared (instability 0.1111) depends on feature src/app/features/members (instability 0.2)',
    ],
    [
      ['catalog:domain', 'fines:face'],
      'src/app/features/catalog',
      'feature src/app/features/catalog (instability 0.5) depends on feature src/app/features/fines (instability 0.6667)',
    ],
  ])('reports %j on a real project path with one fix', (extra, expectedPath, pair) => {
    const reportRoot = temporaryRoot();
    writeFileSync(
      path.join(reportRoot, 'imports.json'),
      JSON.stringify(libraryModules(features, [...uses, extra])),
    );

    const [finding] = readCouplingFindings(reportRoot).filter(
      ({ classification }) => classification === 'enforceable',
    );

    expect(finding?.path).toBe(expectedPath);
    expect(finding?.message).toBe(
      `Keep feature dependencies pointing at more stable units: ${pair}. Depend on the other side's public face, or move the code that joins them into the composition root.`,
    );
  });
});

describe('scanning imports on the engine', () => {
  function scanContext(files: readonly string[]) {
    const projectRoot = temporaryRoot();
    for (const file of files) {
      mkdirSync(path.dirname(path.join(projectRoot, file)), { recursive: true });
      writeFileSync(path.join(projectRoot, file), '');
    }
    return { projectRoot, reportRoot: temporaryRoot(), project: { sourceRoots: ['src'] } };
  }

  it('scans the production modules and stores the answer', () => {
    const context = scanContext(['src/app/a.py', 'src/app/test_a.py']);
    writeFileSync(path.join(context.projectRoot, 'src/app/a.py'), 'import os');
    scanImports(context);
    expect(JSON.parse(readFileSync(path.join(context.reportRoot, 'imports.json'), 'utf8'))).toEqual(
      {
        modules: [{ file: 'src/app/a.py', module: 'app.a', isPackage: false }],
        others: [
          { file: 'src/app/test_a.py', module: 'src.app.test_a', kind: 'test', inRoots: true },
        ],
        imports: {
          'src/app/a.py': [
            {
              level: 0,
              module: null,
              names: ['os'],
              line: 1,
              typeOnly: false,
              guarded: false,
              local: false,
              conditional: false,
              aliases: [{ name: 'os', alias: null }],
            },
          ],
          'src/app/test_a.py': [],
        },
      },
    );
  });

  it('identifies an unavailable engine as a coupling failure', () => {
    const context = scanContext(['src/app/a.py']);
    expect(() => scanImports({ ...context, env: { NITPICKER_ENGINE: 'off' } })).toThrow(
      expect.objectContaining({ rule: 'coupling-failed' }),
    );
  });

  it('does not start the engine when there is nothing to scan', () => {
    const context = scanContext([]);

    scanImports(context);

    expect(JSON.parse(readFileSync(path.join(context.reportRoot, 'imports.json'), 'utf8'))).toEqual(
      { modules: [], others: [], imports: {} },
    );
  });
});
