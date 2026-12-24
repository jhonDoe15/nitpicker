import { describe, expect, it } from 'vitest';
import { JSON_NULL } from '../analysis/typed/json-null.mts';
import type {
  ImportsByFile,
  ImportStatement,
  JsonNull,
  OtherModule,
  PythonModule,
} from '../analysis/typed/python-graph-types.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import { probedTops, unresolvedImportFindings } from './unresolved-imports.mts';
import type { DeclaredNames, DistributionScan } from './typed/import-scan-types.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

type Files = Readonly<Record<string, string>>;
type FindingsOptions = {
  readonly files?: Files;
  readonly scan?: DistributionScan;
  readonly modules?: readonly PythonModule[];
  readonly others?: readonly OtherModule[];
  readonly declared?: DeclaredNames;
};

function directory(files: Files): string {
  const root = temporaryRoot('nitpicker-python-unresolved-');
  writeFiles(root, files);
  return root;
}

const FILES = {
  'src/app/__init__.py': '',
  'src/app/orders.py': '',
  'src/app/billing/__init__.py': '',
  'src/app/billing/invoice.py': '',
  'src/app/native/_speedups.cpython-312-x86_64-linux-gnu.so': '',
  'src/app/data/schema.json': '{}',
  'tests/__init__.py': '',
  'tests/helpers.py': '',
  'tests/test_orders.py': '',
  'noxfile.py': '',
};
const MODULES: PythonModule[] = [
  { file: 'src/app/__init__.py', module: 'app', isPackage: true },
  { file: 'src/app/orders.py', module: 'app.orders', isPackage: false },
  { file: 'src/app/billing/__init__.py', module: 'app.billing', isPackage: true },
  { file: 'src/app/billing/invoice.py', module: 'app.billing.invoice', isPackage: false },
  { file: 'noxfile.py', module: 'noxfile', isPackage: false },
];
const OTHERS: OtherModule[] = [
  { file: 'tests/__init__.py', module: 'tests', kind: 'other', inRoots: false },
  { file: 'tests/helpers.py', module: 'tests.helpers', kind: 'other', inRoots: false },
  { file: 'tests/test_orders.py', module: 'tests.test_orders', kind: 'test', inRoots: false },
];
const SCAN: DistributionScan = {
  stdlib: ['os', 'json', 'logging'],
  modules: { requests: ['requests'], yaml: ['PyYAML'] },
  importable: ['editable_tool'],
};
const DECLARED: DeclaredNames = {
  manifest: 'pyproject.toml',
  dependencies: [
    {
      name: 'scikit-learn',
      normalized: 'scikit-learn',
      group: 'optional',
      file: 'pyproject.toml',
      versions: '',
    },
    {
      name: 'markdown-it-py',
      normalized: 'markdown-it-py',
      group: 'production',
      file: 'pyproject.toml',
      versions: '',
    },
    {
      name: 'python-dateutil',
      normalized: 'python-dateutil',
      group: 'optional',
      file: 'pyproject.toml',
      versions: '',
    },
  ],
};

const plain = (names: string[], line = 1): ImportStatement => ({
  level: 0,
  module: JSON_NULL,
  names,
  line,
});
const from = (module: string, names = ['x'], line = 1): ImportStatement => ({
  level: 0,
  module,
  names,
  line,
});
const relative = (
  level: number,
  module: string | JsonNull,
  names = ['x'],
  line = 1,
): ImportStatement => ({ level, module, names, line });

function findingsFor(
  imports: ImportsByFile,
  {
    files = FILES,
    scan = SCAN,
    modules = MODULES,
    others = OTHERS,
    declared = DECLARED,
  }: FindingsOptions = {},
) {
  return unresolvedImportFindings({
    projectRoot: directory(files),
    imports: { modules, others, imports },
    scan,
    declared,
  });
}

function summary(findings: readonly IngestedFinding[]) {
  return findings.map(({ path: file, identity, location }) => [file, identity, location?.line]);
}

describe('Python unresolved imports', () => {
  it('resolves the standard library, installed packages, project files and declared names', () => {
    const imports = {
      'src/app/orders.py': [
        plain(['os', 'json', 'requests', 'yaml.loader', 'editable_tool', 'scikit_learn']),
        plain(['markdown_it.token', 'dateutil']),
        from('__future__', ['annotations']),
        from('app.billing.invoice'),
        from('app.billing', ['invoice']),
        plain(['app.native._speedups', 'app.data']),
        relative(1, 'billing.invoice'),
        relative(1, JSON_NULL, ['anything']),
        from('logging.handlers'),
      ],
      'tests/test_orders.py': [from('tests.helpers'), plain(['helpers']), from('app.orders')],
    };

    expect(findingsFor(imports)).toEqual([]);
  });
  it('reports an unknown top-level name and a missing project module, once per file', () => {
    const imports = {
      'src/app/orders.py': [
        plain(['reqeusts'], 3),
        from('app.payments', ['charge'], 4),
        plain(['app.billing.refunds'], 5),
        plain(['app.orders.sub'], 6),
        relative(1, 'missing', ['x'], 7),
        relative(2, 'nowhere', ['x'], 8),
        plain(['reqeusts'], 9),
      ],
      'tests/test_orders.py': [from('tests.fixtures', ['make'], 2)],
    };

    expect(summary(findingsFor(imports))).toEqual([
      ['src/app/orders.py', 'unresolved:reqeusts', 3],
      ['src/app/orders.py', 'unresolved:app.payments', 4],
      ['src/app/orders.py', 'unresolved:app.billing.refunds', 5],
      ['src/app/orders.py', 'unresolved:app.orders.sub', 6],
      ['src/app/orders.py', 'unresolved:.missing', 7],
      ['src/app/orders.py', 'unresolved:..nowhere', 8],
      ['tests/test_orders.py', 'unresolved:tests.fixtures', 2],
    ]);
  });
  it('names the fix for an absolute and a relative import', () => {
    const imports = {
      'src/app/orders.py': [plain(['reqeusts'], 3), relative(1, 'missing', ['x'], 7)],
    };

    expect(findingsFor(imports)).toEqual([
      {
        tool: 'dependencies',
        rule: 'unresolved-import',
        path: 'src/app/orders.py',
        identity: 'unresolved:reqeusts',
        classification: 'enforceable',
        location: { line: 3 },
        message:
          'Import reqeusts resolves to no module or package. Fix the module name, or install the package and list it in pyproject.toml',
      },
      {
        tool: 'dependencies',
        rule: 'unresolved-import',
        path: 'src/app/orders.py',
        identity: 'unresolved:.missing',
        classification: 'enforceable',
        location: { line: 7 },
        message: 'Import .missing resolves to no module or package. Fix the module path',
      },
    ]);
  });
  it('skips type-only and guarded imports, tool-run files and files that are not tests', () => {
    const imports = {
      'src/app/orders.py': [
        { ...plain(['_typeshed']), typeOnly: true },
        { ...plain(['ujson']), guarded: true },
      ],
      'noxfile.py': [plain(['nox'])],
      'tests/helpers.py': [plain(['missing_helper'])],
      'tests/test_orders.py': [{ ...plain(['written_by_the_test']), local: true }],
    };

    expect(findingsFor(imports)).toEqual([]);
  });
  it('checks a function-local import in production code', () => {
    const imports = { 'src/app/orders.py': [{ ...plain(['reqeusts']), local: true }] };

    expect(summary(findingsFor(imports))).toEqual([
      ['src/app/orders.py', 'unresolved:reqeusts', 1],
    ]);
  });
  it('trusts a package or module that rewires the module path', () => {
    const files = {
      ...FILES,
      'src/app/__init__.py': '__path__ = extend_path(__path__, __name__)\n',
    };
    const aliased = { ...FILES, 'src/app/orders.py': 'sys.modules["app.orders.legacy"] = x\n' };

    expect(findingsFor({ 'src/app/orders.py': [from('app.plugins')] }, { files })).toEqual([]);
    expect(
      findingsFor(
        { 'src/app/billing/invoice.py': [from('app.orders.legacy')] },
        { files: aliased },
      ),
    ).toEqual([]);
  });
  it('checks nothing without the environment probe of an older scan', () => {
    const scan = { stdlib: SCAN['stdlib'], modules: SCAN['modules'] };

    expect(findingsFor({ 'src/app/orders.py': [plain(['reqeusts'])] }, { scan })).toEqual([]);
  });
  it('lists the top-level names to probe in the environment', () => {
    expect(
      probedTops({
        imports: {
          'a.py': [
            plain(['b.c', 'os']),
            from('requests.adapters'),
            relative(1, 'local'),
            { ...plain(['typed']), typeOnly: true },
            { ...plain(['optional']), guarded: true },
          ],
        },
      }),
    ).toEqual(['b', 'os', 'requests']);
  });
  it('leaves test data, tool configuration and tool-run files alone', () => {
    const others = [
      ...OTHERS,
      {
        file: 'tests/data/test_sample.py',
        module: 'tests.data.test_sample',
        kind: 'test',
        inRoots: false,
      },
      {
        file: 'tests/fixtures/pkg/main_test.py',
        module: 'tests.fixtures.pkg.main_test',
        kind: 'test',
        inRoots: false,
      },
    ];
    const modules = [
      ...MODULES,
      { file: 'website/conf.py', module: 'website.conf', isPackage: false },
      { file: 'hatch_build.py', module: 'hatch_build', isPackage: false },
      { file: 'tasks.py', module: 'tasks', isPackage: false },
    ];
    const imports = Object.fromEntries(
      [...others, ...modules].map(({ file }) => [file, [plain(['nowhere_to_be_found'])]]),
    );

    expect(summary(findingsFor(imports, { modules, others }))).toEqual([
      ['src/app/__init__.py', 'unresolved:nowhere_to_be_found', 1],
      ['src/app/orders.py', 'unresolved:nowhere_to_be_found', 1],
      ['src/app/billing/__init__.py', 'unresolved:nowhere_to_be_found', 1],
      ['src/app/billing/invoice.py', 'unresolved:nowhere_to_be_found', 1],
      ['tests/test_orders.py', 'unresolved:nowhere_to_be_found', 1],
    ]);
  });
  it('matches a declared or build requirement whose import name differs', () => {
    const declared = {
      manifest: 'pyproject.toml',
      dependencies: ['pillow', 'opencv-python-headless', 'pywin32', 'django-environ'].map(
        (name) => ({
          name,
          normalized: name,
          group: 'optional',
          file: 'pyproject.toml',
          versions: '',
        }),
      ),
    };
    const files = {
      ...FILES,
      'pyproject.toml': '[build-system]\nrequires = ["hatchling>=1.20", "hatch-vcs"]\n',
    };
    const imports = {
      'src/app/orders.py': [
        plain(['PIL.Image', 'cv2', 'win32api', 'pywintypes', 'environ', 'hatchling']),
        plain(['sklearn'], 2),
      ],
    };

    expect(summary(findingsFor(imports, { files, declared }))).toEqual([
      ['src/app/orders.py', 'unresolved:sklearn', 2],
    ]);
  });
  it('trusts generated modules, and compiled modules when the project builds extensions', () => {
    const imports = {
      'src/app/orders.py': [
        from('app._version'),
        relative(1, '_version'),
        from('app.billing.invoice_pb2'),
        from('app._core', ['add'], 4),
        from('app.native.missing.deep', ['x'], 5),
      ],
    };
    const compiled = {
      ...FILES,
      'pyproject.toml': '[build-system]\nrequires = ["meson-python", "numpy"]\n',
    };

    expect(summary(findingsFor(imports))).toEqual([
      ['src/app/orders.py', 'unresolved:app._core', 4],
      ['src/app/orders.py', 'unresolved:app.native.missing.deep', 5],
    ]);
    expect(summary(findingsFor(imports, { files: compiled }))).toEqual([
      ['src/app/orders.py', 'unresolved:app.native.missing.deep', 5],
    ]);
  });
  it('finds a compiled module beside the importing file or above it', () => {
    const files = { ...FILES, 'fast_ext.cpython-312-x86_64-linux-gnu.so': '' };

    expect(findingsFor({ 'tests/test_orders.py': [plain(['fast_ext'])] }, { files })).toEqual([]);
  });
  it('resolves a package spread over several source roots', () => {
    const files = {
      'services/a/app/__init__.py': '',
      'services/a/app/x.py': '',
      'services/b/app/__init__.py': '',
      'services/b/app/y.py': '',
      'services/b/app/z.py': '',
    };
    const modules = [
      { file: 'services/a/app/__init__.py', module: 'app', isPackage: true },
      { file: 'services/a/app/x.py', module: 'app.x', isPackage: false },
      { file: 'services/b/app/y.py', module: 'app.y', isPackage: false },
      { file: 'services/b/app/z.py', module: 'app.z', isPackage: false },
    ];
    const imports = {
      'services/b/app/y.py': [from('app.z'), from('app.x'), from('app.w', ['q'], 3)],
    };

    expect(summary(findingsFor(imports, { files, modules, others: [] }))).toEqual([
      ['services/b/app/y.py', 'unresolved:app.w', 3],
    ]);
  });
  it('checks only project modules in an environment with nothing installed', () => {
    const scan = { ...SCAN, modules: {} };
    const imports = { 'src/app/orders.py': [plain(['requests', 'app.gone'], 2)] };

    expect(summary(findingsFor(imports, { scan }))).toEqual([
      ['src/app/orders.py', 'unresolved:app.gone', 2],
    ]);
  });
  it('reports a file listed twice once, and leaves a relative import above the top package alone', () => {
    const modules = [
      ...MODULES,
      { file: 'src/app/orders.py', module: 'src.app.orders', isPackage: false },
    ];
    const imports = { 'src/app/orders.py': [plain(['reqeusts'], 2), relative(3, 'far', ['x'])] };

    expect(summary(findingsFor(imports, { modules }))).toEqual([
      ['src/app/orders.py', 'unresolved:reqeusts', 2],
    ]);
  });
});

describe('a scan and a report that leave parts out', () => {
  it('probes nothing without scanned imports', () => {
    expect(probedTops({})).toEqual([]);
  });

  it('checks the project modules when the scan lists only what is importable', () => {
    const projectRoot = directory(FILES);
    const imports = {
      modules: MODULES,
      imports: { 'src/app/orders.py': [{ level: 0, module: JSON_NULL, names: ['app.gone'] }] },
    };

    expect(
      unresolvedImportFindings({
        projectRoot,
        imports,
        scan: { importable: [] },
        declared: DECLARED,
      }),
    ).toEqual([
      {
        tool: 'dependencies',
        rule: 'unresolved-import',
        path: 'src/app/orders.py',
        identity: 'unresolved:app.gone',
        classification: 'enforceable',
        message:
          'Import app.gone resolves to no module or package. Fix the module name, or install the package and list it in pyproject.toml',
      },
    ]);
  });
});
