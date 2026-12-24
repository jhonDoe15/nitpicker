import { chmodSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  readProjectCoverage,
  UNTESTABLE_LINES,
  writeCoverageConfig,
  writeUnmeasuredConfig,
} from './python-coverage-config.mts';
import { javascriptPattern } from '../../../ingest/coverage-reports/exhaustive-match.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-python-coverage-config-');
  writeFiles(root, files);
  return root;
}

const PROCESS_RUN = {
  concurrency: ['multiprocessing', 'thread'],
  plugins: ['django_coverage_plugin'],
};

describe('the coverage settings of the project', () => {
  it.each([
    [
      '.coveragerc',
      '[run]\nbranch = False\nconcurrency = multiprocessing, thread\nplugins =\n    django_coverage_plugin\nomit = src/demo/generated.py\n[report]\nomit = */migrations/*\n',
    ],
    [
      'setup.cfg',
      '[metadata]\nname = demo\n[coverage:run]\nconcurrency =\n    multiprocessing\n    thread\nplugins = django_coverage_plugin\nomit = src/demo/generated.py\n[coverage:report]\nomit = */migrations/*\n',
    ],
    [
      'tox.ini',
      '[coverage:run]\nconcurrency = multiprocessing,thread\nplugins = django_coverage_plugin\nomit = src/demo/generated.py\n[coverage:report]\nomit = */migrations/*\n',
    ],
    [
      'pyproject.toml',
      '[tool.coverage.run]\nbranch = false\nconcurrency = ["multiprocessing", "thread"]\nplugins = ["django_coverage_plugin"]\nomit = ["src/demo/generated.py"]\n[tool.coverage.report]\nomit = ["*/migrations/*"]\n',
    ],
  ])(
    'carries over concurrency and plugins from %s, and leaves omit to the opt-in',
    (file, text) => {
      expect(readProjectCoverage(project({ [file]: text }))).toEqual(PROCESS_RUN);
    },
  );

  it('reads the subprocess patch and the [coverage:run] section of .coveragerc', () => {
    const root = project({ '.coveragerc': '[coverage:run]\npatch = subprocess\n' });

    expect(readProjectCoverage(root)).toEqual({ patch: ['subprocess'] });
  });

  it('keeps reading a list across comment and blank lines, as configparser does', () => {
    const root = project({
      '.coveragerc':
        '[run]\nplugins =\n    a\n    # legacy\n\n    b\nconcurrency =\n # the workers\n    multiprocessing\n',
    });

    expect(readProjectCoverage(root)).toEqual({
      plugins: ['a', 'b'],
      concurrency: ['multiprocessing'],
    });
  });

  it.each([
    [
      '.coveragerc before setup.cfg and pyproject.toml',
      {
        '.coveragerc': '[run]\nconcurrency = thread\n',
        'setup.cfg': '[coverage:run]\nconcurrency = gevent\n',
        'pyproject.toml': '[tool.coverage.run]\nconcurrency = ["eventlet"]\n',
      },
      ['thread'],
    ],
    [
      'setup.cfg before pyproject.toml',
      {
        'setup.cfg': '[coverage:run]\nconcurrency = gevent\n',
        'pyproject.toml': '[tool.coverage.run]\nconcurrency = ["eventlet"]\n',
      },
      ['gevent'],
    ],
    [
      'pyproject.toml when the others have no coverage section',
      {
        'setup.cfg': '[metadata]\nname = demo\n',
        'tox.ini': '[testenv]\ncommands = pytest\n',
        'pyproject.toml': '[tool.coverage.run]\nconcurrency = ["eventlet"]\n',
      },
      ['eventlet'],
    ],
  ])('reads %s, the order coverage.py uses', (_, files, concurrency) => {
    const root = project(files);

    expect(readProjectCoverage(root)).toEqual({ concurrency });
  });

  it('stops at the first file with any coverage section, even without [run]', () => {
    const root = project({
      'tox.ini': '[coverage:report]\nshow_missing = True\n',
      'pyproject.toml': '[tool.coverage.run]\nconcurrency = ["gevent"]\n',
    });

    expect(readProjectCoverage(root)).toEqual({});
    expect(readProjectCoverage(project({ 'pyproject.toml': '[project]\n' }))).toEqual({});
  });

  it('writes the settings after its own, keeping the test files out of measurement', () => {
    const root = project({
      '.coveragerc':
        '[run]\nconcurrency = multiprocessing\nomit = */gen/*\n[report]\nomit = legacy/*\n',
    });
    const reportRoot = project({});

    const config = writeCoverageConfig(
      { projectRoot: root, reportRoot, toolPrecedence: { coverage: ['project', 'nitpicker'] } },
      ['src', 'lib'],
    );

    expect(config).toBe(path.join(reportRoot, 'coveragerc'));
    expect(readFileSync(config, 'utf8')).toBe(
      [
        '[run]',
        'branch = True',
        'parallel = False',
        'source =',
        `    ${path.join(root, 'src')}`,
        `    ${path.join(root, 'lib')}`,
        'omit =',
        '    */test_*.py',
        '    */*_test.py',
        '    */conftest.py',
        '    */tests/*',
        '    */test/*',
        `    ${path.join(root, 'testing/*')}`,
        '    */gen/*',
        'concurrency =',
        '    multiprocessing',
        '[report]',
        'omit =',
        `    ${path.join(root, 'legacy/*')}`,
        'exclude_lines =',
        ...UNTESTABLE_LINES.map((pattern) => `    ${pattern}`),
        'partial_branches =',
        '',
      ].join('\n'),
    );
  });

  it.each([
    ['    def write(self, text: str) -> object: ...', true],
    ['    async def read(self) -> bytes: ...  # stub', true],
    ['    def writelines(\n        self,\n        rows: list[str],\n    ) -> object: ...', true],
    ['    def get[T](self, key: Callable[[int], T] = f(1)) -> dict[str, T]: ...', true],
    ['    def get(self) -> dict[\n        str, int\n    ]: ...', true],
    ['        case _:\n            assert_never(color)', true],
    ['        case _:  # all\n            typing_extensions.assert_never(c)\n\n    return 2', true],
    ['    def write(self, text: str) -> object:', false],
    ['def first(x):\n    ...\n    return compute(x)', false],
    ['    except (\n        ValueError,\n    ):\n        ...\n        return -1', false],
    ['    if (\n        x\n    ): ...', false],
    ['    with (\n        open(a) as b,\n    ): ...', false],
    ['class A(\n    Base,\n): ...', false],
    ['def make(): return lambda: ...', false],
    ['    return ...', false],
    ['        case _:\n            return "other"', false],
    ['        case _:\n            assert_never(c)\n            return 0', false],
    ['        case _:\n            assert_never(c)\n\n            print(c)', false],
    ['        case _: assert_never(c)', false],
    ['        case _:\n            assert_never(compute())', false],
    ['        case _:\n            mylib.assert_never(c)', false],
    ['    else:\n        assert_never(x)', false],
    ['    assert_never(a) if a > 100 else print(a)', false],
    ['handler: Callable[..., int] = run', false],
  ])('excludes %j only when no honest test can run it: %s', (source, excluded) => {
    const config = readFileSync(
      writeCoverageConfig({ projectRoot: project({}), reportRoot: project({}) }, ['src']),
      'utf8',
    );
    const excludeSection = config.split('exclude_lines =\n')[1] ?? '';
    const patterns = (excludeSection.split('\npartial_branches')[0] ?? '')
      .split('\n')
      .map((pattern) => javascriptPattern(pattern.trim(), 'mu'));

    expect(patterns.some((pattern) => pattern.test(source))).toBe(excluded);
  });
});

describe('the project coverage config under tools.coverage', () => {
  const PYPROJECT = [
    '[tool.coverage.run]',
    'timid = true',
    'branch = false',
    'source = ["elsewhere"]',
    'omit = ["src/gen/*"]',
    '[tool.coverage.report]',
    'exclude_lines = ["pragma: no cover"]',
    'exclude_also = ["def __repr__"]',
    'partial_branches = ["pragma: no branch"]',
    'fail_under = 100',
    '',
  ].join('\n');
  const TEST_OMITS = ['*/test_*.py', '*/*_test.py', '*/conftest.py', '*/tests/*', '*/test/*'];
  const OPTED_EXCLUSIONS = {
    excluded: ['pragma: no cover', 'def __repr__'],
    partial: ['pragma: no branch'],
  };
  function listed(key: string, values: readonly string[]) {
    return [`${key} =`, ...values.map((value) => `    ${value}`)];
  }

  function expected(
    projectRoot: string,
    {
      omit = [],
      run = [],
      excluded = [],
      partial = [],
    }: {
      omit?: readonly string[];
      run?: readonly string[];
      excluded?: readonly string[];
      partial?: readonly string[];
    },
  ) {
    return [
      '[run]',
      'branch = True',
      'parallel = False',
      ...listed('source', [path.join(projectRoot, 'src')]),
      ...listed('omit', [...TEST_OMITS, path.join(projectRoot, 'testing/*'), ...omit]),
      ...run,
      '[report]',
      ...listed('exclude_lines', [...UNTESTABLE_LINES, ...excluded]),
      ...listed('partial_branches', partial),
      '',
    ].join('\n');
  }

  function written(
    precedence: string[] | undefined,
    {
      files = { 'pyproject.toml': PYPROJECT },
      policyFiles,
    }: {
      files?: Readonly<Record<string, string>>;
      policyFiles?: Readonly<Record<string, string>>;
    } = {},
  ) {
    const projectRoot = project(files);
    const policyRoot = policyFiles === undefined ? projectRoot : project(policyFiles);
    const context = {
      projectRoot,
      policyRoot,
      reportRoot: project({}),
      toolPrecedence: precedence === undefined ? undefined : { coverage: precedence },
    };
    return { text: readFileSync(writeCoverageConfig(context, ['src']), 'utf8'), projectRoot };
  }

  it('reads only the process options without the opt-in', () => {
    const { text, projectRoot } = written(['nitpicker']);

    expect(text).toBe(expected(projectRoot, {}));
  });

  it.each([[['project', 'nitpicker']], [['project']]])(
    'adds the project exclusions and run options when the project is listed first (%j)',
    (precedence) => {
      const { text, projectRoot } = written(precedence);

      expect(text).toBe(
        expected(projectRoot, {
          omit: [path.join(projectRoot, 'src/gen/*')],
          run: ['timid = True'],
          ...OPTED_EXCLUSIONS,
        }),
      );
    },
  );

  it('keeps the nitpicker exclusions and omits alone when nitpicker is listed first', () => {
    const { text, projectRoot } = written(['nitpicker', 'project']);

    expect(text).toBe(expected(projectRoot, { run: ['timid = True'] }));
  });

  it('refuses a run value coverage does not take, so it cannot add lines to the config', () => {
    const run = (line: string) => ({
      files: { 'pyproject.toml': `[tool.coverage.run]\n${line}\n` },
    });

    expect(() =>
      written(['project'], run('dynamic_context = "test_function\\n[run]\\nbranch = false"')),
    ).toThrow(
      /^The coverage config pyproject\.toml sets run dynamic_context = "test_function\\n\[run\]\\nbranch = false", but coverage takes test_function: fix it/,
    );
    expect(() => written(['project'], run('core = "ctrace\\nsource = x"'))).toThrow(
      /sets run core = .*, but coverage takes ctrace, pytrace, sysmon/,
    );
    expect(() => written(['project'], run('timid = "maybe"'))).toThrow(
      /sets run timid = "maybe", but coverage takes true or false/,
    );
    expect(() => written(['project'], run('disable_warnings = ["a b"]'))).toThrow(
      /sets run disable_warnings = "a b", but coverage takes warning names/,
    );
    const ini = written(['project'], {
      files: { 'setup.cfg': '[coverage:run]\ntimid = yes\ncore = sysmon\n' },
    });

    expect(ini.text).toBe(expected(ini.projectRoot, { run: ['timid = True', 'core = sysmon'] }));
  });

  it('reads the config of the head checkout and resolves omit in the checked snapshot', () => {
    const { text, projectRoot } = written(['project', 'nitpicker'], {
      files: { '.coveragerc': '[report]\nexclude_lines = base only\n' },
      policyFiles: { 'pyproject.toml': PYPROJECT },
    });

    expect(text).toBe(
      expected(projectRoot, {
        omit: [path.join(projectRoot, 'src/gen/*')],
        run: ['timid = True'],
        ...OPTED_EXCLUSIONS,
      }),
    );
  });

  it('reads regexes one per line from an ini file, commas included', () => {
    const { text, projectRoot } = written(['project'], {
      files: {
        'setup.cfg': '[coverage:report]\nexclude_also =\n    raise AssertionError(.*, .*)\n',
      },
    });

    expect(text).toBe(expected(projectRoot, { excluded: ['raise AssertionError(.*, .*)'] }));
  });

  it('writes the disabled warnings one per line', () => {
    const { text, projectRoot } = written(['project'], {
      files: { '.coveragerc': '[run]\ndisable_warnings = no-data-collected, no-ctracer\n' },
    });

    expect(text).toBe(
      expected(projectRoot, {
        run: ['disable_warnings =', '    no-data-collected', '    no-ctracer'],
      }),
    );
  });

  it('fails on a coverage config that does not parse, even without the opt-in', () => {
    expect(() => written(undefined, { files: { 'pyproject.toml': '[tool.coverage\n' } })).toThrow(
      /^The coverage config could not be parsed \(pyproject\.toml: [\s\S]+\): fix it$/u,
    );
  });

  it('fails when the project is listed without a coverage config, or with one that does not parse', () => {
    expect(() => written(['project'], { files: { 'pyproject.toml': '[project]\n' } })).toThrow(
      /^"tools\.coverage\.precedence" lists "project" but a coverage config .* is missing/,
    );
    expect(() => written(['project'], { files: { 'pyproject.toml': '[tool.coverage\n' } })).toThrow(
      /^The coverage config pyproject\.toml could not be parsed/,
    );
  });
});

describe.skipIf(process.platform === 'win32' || process.getuid?.() === 0)(
  'a coverage config that cannot be read',
  () => {
    it.each([
      [
        '.coveragerc',
        undefined,
        /^The coverage config could not be parsed \(\.coveragerc: EACCES/u,
      ],
      ['.coveragerc', ['project'], /^The coverage config \.coveragerc could not be parsed/u],
      ['setup.cfg', ['project'], /^The coverage config setup\.cfg could not be parsed/u],
    ])('is named: %s with precedence %j', (file, precedence, message) => {
      const projectRoot = project({ [file]: '[coverage:run]\nbranch = true\n' });
      chmodSync(path.join(projectRoot, file), 0);
      const context = {
        projectRoot,
        reportRoot: project({}),
        toolPrecedence: precedence === undefined ? undefined : { coverage: precedence },
      };

      expect(() => writeCoverageConfig(context, ['src'])).toThrow(message);
    });
  },
);

describe('the config of the report on files the tests did not measure', () => {
  it('omits in the report what the test run and the opted-in project omit', () => {
    const projectRoot = project({
      '.coveragerc': '[run]\nomit = src/skipped.py\n[report]\nomit = */migrations/*\n',
    });
    const config = writeUnmeasuredConfig(
      { projectRoot, reportRoot: projectRoot, toolPrecedence: { coverage: ['project'] } },
      ['src'],
    );
    const [, report] = readFileSync(config, 'utf8').split('[report]\n');

    expect(report?.split('exclude_lines')[0]).toBe(
      [
        'omit =',
        '    */test_*.py',
        '    */*_test.py',
        '    */conftest.py',
        '    */tests/*',
        '    */test/*',
        `    ${path.join(projectRoot, 'testing/*')}`,
        `    ${path.join(projectRoot, 'src/skipped.py')}`,
        '    */migrations/*',
        '',
      ].join('\n'),
    );
  });
});
