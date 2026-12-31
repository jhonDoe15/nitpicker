import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../core/diff/git/test-support/git-checkout.mts';
import { createScratch } from '../test-support/scratch.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import {
  pythonFileLimitFindings,
  readPythonFunctions,
  readPythonStructureFindings,
  structure,
  STRUCTURE_REPORT,
} from './python-structure.mts';
import { failureOf } from '../test-support/runs/failure-of.mts';

type Row = Readonly<Record<string, unknown>>;
type Files = Readonly<Record<string, string>>;

const { gitCheckout } = useGitCheckouts();

const scratch = createScratch();

afterEach(scratch.cleanup);

const SOURCE = [
  'class Service:',
  '    def handle(self, a, b, c):',
  '        return a',
  '',
  '    def run(self):',
  '        if self:',
  '            return 1',
  '',
].join('\n');

const project = (files: Files = {}) =>
  scratch.project({ files: { 'src/demo/service.py': SOURCE, ...files } });

const entry = (fields: Row): Row => ({
  file: 'src/demo/service.py',
  name: 'Service.handle',
  start: 2,
  end: 3,
  lines: 2,
  statements: 1,
  maxControlNesting: 0,
  parameters: 3,
  ...fields,
});

describe('the structure step', () => {
  it('runs the Python engine on the listed source files', () => {
    const { context, reportRoot } = project();

    structure(context);

    expect(parseJson(readFileSync(path.join(reportRoot, STRUCTURE_REPORT), 'utf8'))).toEqual([
      entry({ definition: 2, bodyStart: 3, overload: false, complexity: 1 }),
      entry({
        name: 'Service.run',
        start: 5,
        definition: 5,
        bodyStart: 6,
        end: 7,
        lines: 3,
        statements: 2,
        parameters: 0,
        complexity: 2,
        overload: false,
        maxControlNesting: 1,
      }),
    ]);
    expect(readFileSync(path.join(reportRoot, 'python-files.txt'), 'utf8')).toBe(
      'src/demo/service.py\n',
    );
  });

  it('measures a file with syntax newer than the target version', () => {
    const { context, reportRoot } = project({
      'pyproject.toml': '[project]\nrequires-python = ">=3.11"\n',
      'src/demo/new.py': 'type Alias = int\n\ndef new():\n    pass\n',
    });

    structure(context);

    expect(readPythonFunctions(reportRoot).map(({ file }) => file)).toEqual([
      'src/demo/new.py',
      'src/demo/service.py',
      'src/demo/service.py',
    ]);
  });

  it('fails on a file nested too deeply to measure', () => {
    const { context } = project({ 'src/demo/deep.py': `x = ${'1 + '.repeat(100_000)}1\n` });

    const failure = failureOf(() => {
      structure(context);
    });

    expect(fieldOf(failure, 'rule')).toBe('structure-failed');
    expect(textOf(fieldOf(failure, 'message'))).toBe(
      'src/demo/deep.py is too deeply nested, so its functions cannot be measured: split the very long expression or data literal into smaller parts',
    );
  });

  it('fails with the structure-failed rule when the engine is unavailable', () => {
    const { context } = project();

    const failure = failureOf(() => {
      structure({ ...context, env: { NITPICKER_ENGINE: 'off' } });
    });

    expect(fieldOf(failure, 'rule')).toBe('structure-failed');
    expect(textOf(fieldOf(failure, 'message')).includes('nitpicker-engine')).toBe(true);
  });
});

describe('reading the structure report', () => {
  function findingsFor(entries: readonly Row[], files?: Files) {
    const { root, reportRoot } = project(files);
    writeFileSync(path.join(reportRoot, STRUCTURE_REPORT), JSON.stringify(entries));
    return readPythonStructureFindings(reportRoot, root);
  }

  it('reports only the limit violations, with the shared messages', () => {
    const findings = findingsFor([
      entry({ parameters: 4 }),
      entry({ name: 'Service.run', start: 5, end: 7, parameters: 0, maxControlNesting: 3 }),
      entry({ name: 'Service.ok', parameters: 0 }),
    ]);

    expect(findings.map(({ rule, symbol, message }) => ({ rule, symbol, message }))).toEqual([
      {
        rule: 'function-parameters-limit',
        symbol: 'Service.handle',
        message:
          'Service.handle has 4 parameters; limit is 3. If this is intended, add {"rule":"function-parameters-limit","paths":["src/demo/service.py"],"function":"Service.handle","reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
      {
        rule: 'function-control-nesting-limit',
        symbol: 'Service.run',
        message:
          'Service.run nests control flow 3 deep (limit 2). Return early instead of nesting; where the deepest level already does, move the inner loop or callback into a named function, or flatten the lists first. An if/elif chain counts as one level; use match, a dict lookup or a helper function for what nests inside a branch. If this is intended, add {"rule":"function-control-nesting-limit","paths":["src/demo/service.py"],"function":"Service.run","reason":"..."} to "exceptions" in nitpicker.config.json.',
      },
    ]);
    expect(
      findings.every(
        ({ tool, classification }) => tool === 'structure' && classification === 'enforceable',
      ),
    ).toBe(true);
  });

  it('fails a function whose cyclomatic complexity is above the limit', () => {
    const findings = findingsFor([
      entry({ complexity: 16 }),
      entry({ name: 'Service.ok', complexity: 15 }),
    ]);

    expect(findings.map(({ rule, message }) => [rule, message])).toEqual([
      [
        'function-complexity-limit',
        'Service.handle has cyclomatic complexity 16; limit is 15. Move each group of branches into a function named for the decision it makes, or replace a branch chain with a lookup. If this is intended, add {"rule":"function-complexity-limit","paths":["src/demo/service.py"],"function":"Service.handle","reason":"..."} to "exceptions" in nitpicker.config.json.',
      ],
    ]);
  });

  it('identifies a function by its name and text, not its line, and ratchets by name and metric', () => {
    const [before] = findingsFor([entry({ parameters: 4 })]);
    const [moved] = findingsFor([entry({ parameters: 4, start: 3, end: 4 })], {
      'src/demo/service.py': `\n${SOURCE}`,
    });
    const [edited] = findingsFor([entry({ parameters: 4, end: 2 })]);

    expect(moved?.identity).toBe(before?.identity);
    expect(edited?.identity).not.toBe(before?.identity);
    expect(fieldOf(edited?.['ratchet'], 'key')).toBe(fieldOf(before?.['ratchet'], 'key'));
    expect(before?.['ratchet']).toEqual({
      key: 'function:Service.handle:occurrence:1:parameters',
      declarationKey: 'function:Service.handle:declaration:6761e5af17ceff276b3e432b:parameters',
      value: 4,
      worseMessage:
        'Service.handle grew from {base} to 4 parameters (limit 3). Group related parameters into one object instead of adding another. If this is intended, add {"rule":"function-parameters-limit","paths":["src/demo/service.py"],"function":"Service.handle","reason":"..."} to "exceptions" in nitpicker.config.json.',
      worseAllowedForm: 'Group related parameters into one object instead of adding another.',
      heldMessage:
        'Service.handle: 4 parameters (limit 3), allowed because base was {base}; any increase fails.',
    });
  });

  it('keeps the identity of a property setter when another function of that name is added above it', () => {
    const getter = ['    @property', '    def value(self, a, b, c, d):', '        return a'];
    const setter = ['    @value.setter', '    def value(self, a, b, c, d):', '        self.a = a'];
    const source = (lines: readonly string[]): string => `class Service:\n${lines.join('\n')}\n`;
    const named = (start: number): Row =>
      entry({ name: 'Service.value', parameters: 4, start, end: start + 1 });
    const setterIdentity = (lines: readonly string[], starts: readonly number[]) => {
      const findings = findingsFor(starts.map(named), {
        'src/demo/service.py': source(lines),
      });
      return findings.at(-1)?.identity;
    };

    const before = setterIdentity([...getter, '', ...setter], [3, 7]);
    const after = setterIdentity([...getter, '', ...getter, '', ...setter], [3, 7, 11]);

    expect(after).toBe(before);
  });

  it('finds nothing when no function is over a limit', () => {
    expect(findingsFor([entry({})])).toEqual([]);
  });
});

let projectRoot: string;

function write(files: readonly string[], text = 'VALUE = 1\n'): void {
  for (const file of files) {
    mkdirSync(path.join(projectRoot, path.dirname(file)), { recursive: true });
    writeFileSync(path.join(projectRoot, file), text);
  }
}

function findingsWith(policy: Row): unknown[][] {
  return pythonFileLimitFindings(projectRoot, policy).map(
    ({ rule, path: findingPath, identity }) => [rule, findingPath, identity],
  );
}

const limits = { folderFiles: 2 };

describe('Python file limits', () => {
  beforeEach(() => {
    projectRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-file-limits-'));
  });

  afterEach(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });

  it('counts source and test modules apart, and skips non-Python files and tool folders', () => {
    write([
      'src/app/a.py',
      'src/app/b.py',
      'src/app/test_a.py',
      'src/app/test_b.py',
      'src/app/settings.toml',
      'src/app/README.md',
      'tests/test_a.py',
      'tests/test_b.py',
      'tests/conftest.py',
      '.venv/lib/x.py',
      'venv/lib/a.py',
      'venv/lib/b.py',
      'venv/lib/c.py',
      'env/lib/a.py',
      'env/lib/b.py',
      'env/lib/c.py',
      'src/app/__pycache__/a.py',
      'src/app/__pycache__/b.py',
      'src/app/__pycache__/c.py',
    ]);

    expect(findingsWith({ fileLimits: limits })).toEqual([
      ['folder-files-limit', 'tests', 'folder-files:test:3'],
    ]);
  });

  it('counts the tests.py of a Django app as a test module', () => {
    write(['manage.py', 'polls/models.py', 'polls/views.py', 'polls/admin.py', 'polls/tests.py']);

    expect(findingsWith({ fileLimits: limits })).toEqual([
      ['folder-files-limit', 'polls', 'folder-files:source:3'],
    ]);
  });

  it('leaves package markers out of the folder count', () => {
    write(['pkg/__init__.py', 'pkg/a.py', 'pkg/b.py']);

    expect(findingsWith({ fileLimits: limits })).toEqual([]);
  });

  it('checks file and line length with the test-file limit for tests', () => {
    write(['src/app/long.py', 'tests/test_long.py'], 'VALUE = 1\n'.repeat(301));
    write(['src/app/wide.py'], `VALUE = ${'1 + '.repeat(40)}1\n`);

    expect(findingsWith({}).map(([rule, findingPath]) => [rule, findingPath])).toEqual([
      ['file-lines-limit', 'src/app/long.py'],
      ['line-length-limit', 'src/app/wide.py'],
    ]);
  });

  it('keeps production modules when python_files matches every file, testing the testpaths folders', () => {
    write(
      ['pyproject.toml'],
      '[tool.pytest.ini_options]\ntestpaths = ["tests"]\npython_files = ["*.py"]\n',
    );
    write(['app/service.py', 'tests/checks.py'], 'VALUE = 1\n'.repeat(480));

    expect(findingsWith({}).map(([rule, findingPath]) => [rule, findingPath])).toEqual([
      ['file-lines-limit', 'app/service.py'],
    ]);
  });

  it('honours exclude and file-limit exceptions', () => {
    write(['src/gen/a.py', 'src/gen/b.py', 'src/gen/c.py', 'src/icons/a.py', 'src/icons/b.py']);
    write(['src/icons/c.py']);

    expect(
      findingsWith({
        exclude: ['src/gen/**'],
        fileLimits: limits,
        exceptions: [{ rule: 'folder-files-limit', paths: ['src/icons/*'] }],
      }),
    ).toEqual([]);
  });

  it('does not count the modules of git-ignored folders or nested checkouts', () => {
    const modules = ['a.py', 'b.py', 'c.py'];
    const root = gitCheckout(
      {
        'src/app/a.py': '',
        'src/app/b.py': '',
        ...Object.fromEntries(modules.map((name) => [`scratch/${name}`, ''])),
        ...nestedCheckout('agent', Object.fromEntries(modules.map((name) => [name, '']))),
      },
      ['scratch/'],
    );

    expect(pythonFileLimitFindings(root, { fileLimits: limits })).toEqual([]);
  });
});

describe('the functions the structure step measured', () => {
  it('are none before the step has run, and the stored entries after it', () => {
    const { reportRoot } = project();

    expect(readPythonFunctions(reportRoot)).toEqual([]);

    writeFileSync(path.join(reportRoot, STRUCTURE_REPORT), JSON.stringify([entry({})]));

    expect(readPythonFunctions(reportRoot)).toEqual([entry({})]);
  });
});
