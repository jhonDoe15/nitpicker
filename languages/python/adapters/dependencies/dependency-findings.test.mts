import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { readPythonDependencies } from '../../libraries/python-dependencies.mts';
import { readDependencyFindings as untypedRead, scanDependencies } from './dependency-findings.mts';
import { fieldOf, parseJson } from '../../../../shared/values/readers.mts';
import { JSON_NULL } from '../analysis/typed/json-null.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import type { ImportsReport, ImportStatement } from '../analysis/typed/python-graph-types.mts';
import { recordingRun } from '../test-support/runs/recording-run.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

type Row = Readonly<Record<string, unknown>>;
type DependencyRequest = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly snapshot?: string;
};

const readFindings: (request: {
  reportRoot: string;
  projectRoot: string;
  snapshot: string | undefined;
}) => IngestedFinding[] = untypedRead;

function readDependencyFindings({
  reportRoot,
  projectRoot,
  snapshot,
}: DependencyRequest): IngestedFinding[] {
  return readFindings({ reportRoot, projectRoot, snapshot });
}

function directory(files: Readonly<Record<string, string>> = {}): string {
  const root = temporaryRoot('nitpicker-python-dependency-findings-');
  writeFiles(root, files);
  return root;
}

const PYPROJECT = [
  '[project]',
  'dependencies = ["requests", "attrs", "psycopg2-binary", "rich", "tabulate"]',
  '[dependency-groups]',
  'dev = ["pytest", "freezegun"]',
].join('\n');

const SCAN = {
  python: [3, 12],
  stdlib: ['os', 'json'],
  modules: {
    requests: ['requests'],
    attrs: ['attrs'],
    attr: ['attrs'],
    psycopg2: ['psycopg2-binary'],
    rich: ['rich'],
    tabulate: ['tabulate'],
    yaml: ['PyYAML'],
    freezegun: ['freezegun'],
    pytest: ['pytest'],
    google: ['google-auth', 'protobuf'],
  },
  entryPoints: [],
  optional: {},
  references: [],
};

const from = (module: string, names: string[] = ['x']): ImportStatement => ({
  level: 0,
  module,
  names,
});

function reports(
  projectRoot: string,
  { scan = SCAN, imports }: { scan?: Row; imports: ImportsReport },
): { reportRoot: string; projectRoot: string } {
  const declared: unknown = readPythonDependencies(projectRoot);
  const reportRoot = directory({
    'imports.json': JSON.stringify(imports),
    'dependencies.json': JSON.stringify({
      declared,
      scan,
      environment: 'virtualenv',
    }),
  });
  return { reportRoot, projectRoot };
}

const IMPORTS: ImportsReport = {
  modules: [{ file: 'src/app/a.py', module: 'app.a', isPackage: false }],
  others: [{ file: 'tests/test_a.py', module: 'tests.test_a', kind: 'test', inRoots: false }],
  imports: {
    'src/app/a.py': [
      from('requests'),
      { level: 0, module: JSON_NULL, names: ['attr', 'os', 'app.b'] },
      from('yaml'),
      from('freezegun'),
      { ...from('rich'), typeOnly: true },
      from('google.protobuf'),
    ],
    'tests/test_a.py': [from('pytest'), from('yaml')],
  },
};

describe('Python dependency findings', () => {
  it('reports unlisted, dev-only and unused dependencies like the TypeScript preset, and counts a type-only import as use', () => {
    const findings = readDependencyFindings(
      reports(directory({ 'pyproject.toml': PYPROJECT }), { imports: IMPORTS }),
    );

    expect(findings.map(({ rule, path: file, identity }) => [rule, file, identity])).toEqual([
      ['unlisted-dependency', 'src/app/a.py', 'unlisted:pyyaml'],
      ['no-dev-dependency-in-production', 'src/app/a.py', 'dev-only:freezegun'],
      ['unlisted-dependency', 'tests/test_a.py', 'unlisted:pyyaml'],
      ['unused-dependency', 'pyproject.toml', 'unused:tabulate'],
    ]);
    expect(findings.map(({ message }) => message)).toEqual([
      'Package pyyaml is imported (as yaml) but not listed in pyproject.toml. Add it to the project dependencies (a dev dependency group for tests and tooling)',
      'freezegun is only a dev dependency, but production code imports it. Move it to the production dependencies in pyproject.toml',
      'Package pyyaml is imported (as yaml) but not listed in pyproject.toml. Add it to the project dependencies (a dev dependency group for tests and tooling)',
      'Unused dependency tabulate: nothing imports or runs it. Remove it from pyproject.toml',
    ]);
    expect(findings.at(-1)?.location).toEqual({ line: 2 });
  });
  it('counts entry points, string references and the optional backends of a declared package as use', () => {
    const scan = {
      ...SCAN,
      entryPoints: ['rich'],
      references: ['attr'],
      optional: { requests: ['PySocks'] },
      modules: { ...SCAN.modules, socks: ['PySocks'] },
    };
    const projectRoot = directory({
      'pyproject.toml': '[project]\ndependencies = ["requests", "attrs", "rich", "pysocks"]\n',
    });

    expect(
      readDependencyFindings(
        reports(projectRoot, {
          scan,
          imports: { ...IMPORTS, imports: { 'src/app/a.py': [from('requests')] } },
        }),
      ),
    ).toEqual([]);
  });
  it('counts a package the detected framework loads for the project as use, as knip plugins do', () => {
    const scan = {
      ...SCAN,
      modules: { django: ['Django'], PIL: ['pillow'], argon2: ['argon2-cffi'], redis: ['redis'] },
    };
    const declared = '[project]\ndependencies = ["django", "pillow", "argon2-cffi", "redis"]\n';
    const models =
      'from django.db import models\n\n\nclass Photo(models.Model):\n    image = models.ImageField(upload_to="photos/")\n';
    const settings = 'PASSWORD_HASHERS = ["django.contrib.auth.hashers.Argon2PasswordHasher"]\n';
    const run = (files: Readonly<Record<string, string>>) => {
      const projectRoot = directory({ 'pyproject.toml': declared, ...files });
      const imports = {
        modules: Object.keys(files).map((file) => ({
          file,
          module: file.slice(0, -3).replace('/', '.'),
          isPackage: false,
        })),
        others: [],
        imports: { 'shop/models.py': [from('django.db', ['models'])] },
      };
      return readDependencyFindings(reports(projectRoot, { scan, imports })).map(
        ({ message }) => message.split(':')[0],
      );
    };

    expect(run({ 'shop/models.py': models, 'site/settings.py': settings })).toEqual([
      'Unused dependency redis',
    ]);
    expect(run({ 'shop/models.py': 'from django.db import models\n' })).toEqual([
      'Unused dependency pillow',
      'Unused dependency argon2-cffi',
      'Unused dependency redis',
    ]);
  });
  it('checks nothing when the declaration is incomplete, and skips alone on Python before 3.10', () => {
    const incomplete = directory({ 'setup.py': 'setup()\n' });
    expect(readDependencyFindings(reports(incomplete, { imports: IMPORTS }))).toEqual([]);

    const old = reports(directory({ 'pyproject.toml': PYPROJECT }), {
      scan: { python: [3, 9] },
      imports: IMPORTS,
    });
    expect(readDependencyFindings({ ...old, snapshot: 'base' })).toEqual([
      {
        tool: 'dependencies',
        rule: 'tool-skipped',
        path: '.',
        identity: 'tool-skipped',
        classification: 'tool-error',
        message:
          'The dependency checks did not run in the base snapshot: they read the installed distributions with importlib.metadata.packages_distributions, which needs Python 3.10 or newer, and the virtualenv environment runs Python 3.9. The other analyzers still ran.',
      },
    ]);
  });
  it('reports an unresolved import even when the declaration is incomplete', () => {
    const projectRoot = directory({ 'setup.py': 'setup()\n', 'src/app/a.py': '' });
    const imports = {
      ...IMPORTS,
      imports: { 'src/app/a.py': [{ ...from('reqeusts'), line: 2 }, from('app.a')] },
    };

    expect(
      readDependencyFindings(reports(projectRoot, { scan: { ...SCAN, importable: [] }, imports })),
    ).toEqual([
      {
        tool: 'dependencies',
        rule: 'unresolved-import',
        path: 'src/app/a.py',
        identity: 'unresolved:reqeusts',
        classification: 'enforceable',
        location: { line: 2 },
        message:
          'Import reqeusts resolves to no module or package. Fix the module name, or install the package and list it in pyproject.toml',
      },
    ]);
  });
  it('leaves test imports alone when the project declares no dev dependencies', () => {
    const projectRoot = directory({ 'requirements.txt': 'requests\n' });
    const imports = {
      ...IMPORTS,
      imports: { 'src/app/a.py': [from('requests')], 'tests/test_a.py': [from('pytest')] },
    };

    expect(readDependencyFindings(reports(projectRoot, { imports }))).toEqual([]);
  });
  it('scans the project and test files with the project interpreter and stores the answer', () => {
    const projectRoot = directory({ 'requirements.txt': 'requests\n' });
    const reportRoot = directory({ 'imports.json': JSON.stringify(IMPORTS) });
    const { calls, run } = recordingRun(JSON.stringify(SCAN));

    scanDependencies({ reportRoot, projectRoot, launcher: { description: 'uv' } }, run);

    expect(calls[0]?.command.slice(0, 2)).toEqual(['python', '-I']);
    expect(calls[0]?.command[2]?.endsWith('distribution-scan.py')).toBe(true);
    expect(calls[0]?.options).toEqual({ rule: 'dependencies-failed' });
    expect(fieldOf(calls[0]?.request, 'files')).toEqual(['src/app/a.py', 'tests/test_a.py']);
    expect(fieldOf(calls[0]?.request, 'tops')).toEqual([
      'app',
      'attr',
      'freezegun',
      'google',
      'os',
      'pytest',
      'requests',
      'yaml',
    ]);
    const stored = parseJson(readFileSync(path.join(reportRoot, 'dependencies.json'), 'utf8'));
    expect(fieldOf(stored, 'environment')).toBe('uv');
    expect(fieldOf(fieldOf(stored, 'declared'), 'runtime')).toEqual(['requests']);
  });
});

describe('dependency reports that leave parts out', () => {
  const MODULES = IMPORTS.modules;
  const dependency = (name: string, file: string) => ({
    name,
    normalized: name,
    group: 'production',
    file,
  });
  const unused = (name: string, file: string) => ({
    tool: 'dependencies',
    rule: 'unused-dependency',
    path: file,
    identity: `unused:${name}`,
    classification: 'enforceable',
    message: `Unused dependency ${name}: nothing imports or runs it. Remove it from ${file}`,
  });

  it('finds nothing before the dependency scan ran', () => {
    expect(readDependencyFindings({ reportRoot: directory(), projectRoot: directory() })).toEqual(
      [],
    );
  });

  it('rejects a stored report without a manifest', () => {
    const reportRoot = directory({ 'dependencies.json': '{"declared":{"dependencies":[]}}' });

    expect(() => readDependencyFindings({ reportRoot, projectRoot: directory() })).toThrow(
      new TypeError('The dependencies report is malformed'),
    );
  });

  it('gives an unused dependency no line when its file is gone or does not name it', () => {
    const projectRoot = directory({ 'requirements.txt': 'other\n' });
    const declared = {
      manifest: 'requirements.txt',
      complete: true,
      dependencies: [dependency('rich', 'requirements.txt'), dependency('tabulate', 'gone.txt')],
    };
    const reportRoot = directory({
      'imports.json': JSON.stringify({ modules: MODULES, imports: {} }),
      'dependencies.json': JSON.stringify({ declared, scan: SCAN, environment: 'uv' }),
    });

    expect(readDependencyFindings({ reportRoot, projectRoot })).toEqual([
      unused('rich', 'requirements.txt'),
      unused('tabulate', 'gone.txt'),
    ]);
  });

  it('scans a report that lists only production modules', () => {
    const reportRoot = directory({
      'imports.json': JSON.stringify({ modules: MODULES, imports: {} }),
    });
    const { calls, run } = recordingRun(JSON.stringify(SCAN));

    scanDependencies(
      { reportRoot, projectRoot: directory(), launcher: { description: 'uv' } },
      run,
    );

    expect(fieldOf(calls[0]?.request, 'files')).toEqual(['src/app/a.py']);
  });

  it('leaves an import of a package that is not installed to the unresolved check', () => {
    const projectRoot = directory({ 'requirements.txt': 'requests\n' });
    const imports = {
      modules: MODULES,
      imports: { 'src/app/a.py': [from('requests'), from('nowhere')] },
    };

    expect(readDependencyFindings(reports(projectRoot, { imports }))).toEqual([]);
  });
});
