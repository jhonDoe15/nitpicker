import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ToolContext } from '../typed/context/tool-context-types.mts';
import type { PytestProbe } from './typed/project-types.mts';
import type { SpawnResult } from './typed/process-types.mts';
import { environmentError } from './environments/environment-error.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { TROUBLESHOOTING_ANCHORS } from '../../../../shared/messages/troubleshooting.mts';
import { probe, probeVersion, VERSION_PATTERN } from './processes/python-process.mts';
import {
  readOptional,
  readProjectHints,
  ROOT_TEST_DIRECTORIES,
} from '../../catalog/python-project.mts';
import { DJANGO_SCRIPT, readDjangoScript } from './python-django.mts';
import { existingTestFiles, startDirectory } from '../configuration/pytest/python-test-files.mts';
import { JUNIT_REPORT } from '../test-runs/junit-results.mts';
import { pinnedEnvironmentAddopts, pinnedPytestArguments } from '../test-runs/pytest-pins.mts';
import {
  CONFIG_RETRIES_ENVIRONMENT,
  projectRetries,
} from '../test-runs/retries/pytest-retries.mts';

const PYTEST = 'pytest';
const DJANGO = 'django';
const NOSE2 = 'nose2';
export const NO_TESTS_EXIT = 5;
export const PYTEST_PROBE = [
  'python',
  '-c',
  'import importlib.util as u, pytest; print(pytest.__version__, *(int(u.find_spec(m) is not None) for m in ("pytest_cov", "xdist", "pytest_rerunfailures", "pytest_django", "pytest_retry")))',
];
const UNITTEST_FILES = 'python_files=test*.py';
const RUNNER_DISTRIBUTIONS: Readonly<Record<string, string>> = { django: 'Django', nose2: NOSE2 };
export const UNITTEST_SCRIPT = fileURLToPath(
  new URL('../test-runs/unittest_timings.py', import.meta.url),
);
export const PYTEST_SCRIPT = fileURLToPath(
  new URL('../test-runs/pytest_timings.py', import.meta.url),
);

const PYTEST_CONFIGURATION = /^\s*\[(?:tool\.pytest(?:\.ini_options)?|pytest|tool:pytest)\]/m;
const PYTEST_DEPENDENCY = /(?:^|[\s"'=])pytest(?:\b|_)/m;
const PYTEST_STYLE_TEST =
  /^(?:async\s+)?def test_|^(?:import|from)\s+pytest\b|^class Test\w*\s*(?:\(\s*\))?:/m;
const DJANGO_DEPENDENCY = /(?:^|[\s"'=])django(?![\w.-])/im;
const DJANGO_IMPORT = /^\s*(?:from|import)\s+django\b/m;
const NOSE2_DEPENDENCY = /(?:^|[\s"'=])nose2(?![\w.-])/m;
const NOSE2_SECTION = '[unittest]';

function hasPytestFile(projectRoot: string): boolean {
  const conftests = ['', ...ROOT_TEST_DIRECTORIES].map((directory) =>
    path.join(projectRoot, directory, 'conftest.py'),
  );
  return (
    conftests.some((file) => existsSync(file)) ||
    existingTestFiles(projectRoot).some((file: string) =>
      PYTEST_STYLE_TEST.test(readFileSync(insideFolder(projectRoot, file, 'test file'), 'utf8')),
    )
  );
}

function declaresPytest(projectRoot: string, hints: string): boolean {
  return (
    PYTEST_CONFIGURATION.test(hints) ||
    PYTEST_DEPENDENCY.test(hints) ||
    existsSync(path.join(projectRoot, 'pytest.ini'))
  );
}

function usesDjango(projectRoot: string, hints: string): boolean {
  const found = readDjangoScript(projectRoot);
  return found !== undefined && (DJANGO_DEPENDENCY.test(hints) || DJANGO_IMPORT.test(found.text));
}

function listsNose2Plugins(text: string): boolean {
  const lines = text.split(/\r?\n/).map((line) => line.trim());
  const start = lines.indexOf(NOSE2_SECTION);
  if (start === -1) {
    return false;
  }
  const section = lines.slice(start + 1);
  const end = section.findIndex((line) => line.startsWith('['));
  return section.slice(0, end === -1 ? undefined : end).some((line) => /^plugins\s*=/.test(line));
}

function usesNose2(projectRoot: string, hints: string): boolean {
  return (
    existsSync(path.join(projectRoot, 'nose2.cfg')) ||
    listsNose2Plugins(readOptional(path.join(projectRoot, 'unittest.cfg'))) ||
    NOSE2_DEPENDENCY.test(hints)
  );
}

export function detectTestRunner(projectRoot: string, setting?: string): string {
  if (setting !== undefined) {
    return setting;
  }
  const hints = readProjectHints(projectRoot);
  const signals: [string, () => boolean][] = [
    [PYTEST, () => declaresPytest(projectRoot, hints)],
    [DJANGO, () => usesDjango(projectRoot, hints)],
    [NOSE2, () => usesNose2(projectRoot, hints)],
    [PYTEST, () => hasPytestFile(projectRoot)],
  ];
  return signals.find(([, applies]) => applies())?.[0] ?? 'unittest';
}

export function probePytest(context: ToolContext): PytestProbe | undefined {
  const result = probe(context, PYTEST_PROBE);
  const [version, coverage, xdist, rerunfailures, django, retry] =
    result.error === undefined && result.status === 0 ? result.stdout.trim().split(' ') : [];
  return version !== undefined && VERSION_PATTERN.test(version)
    ? {
        version,
        coverage: coverage === '1',
        xdist: xdist === '1',
        rerunfailures: rerunfailures === '1',
        django: django === '1',
        retry: retry === '1',
      }
    : undefined;
}

export function pytestLabel(context: ToolContext): string {
  return `pytest@${probePytest(context)?.version ?? 'missing'}`;
}

function runnerVersion(context: ToolContext, runner: string): string {
  return probeVersion(context, [
    'python',
    '-c',
    `import importlib.metadata as m; print(m.version("${RUNNER_DISTRIBUTIONS[runner] ?? runner}"))`,
  ]);
}

export function testRunnerLabel(context: ToolContext): string {
  const { testRunner } = context.project;
  if (testRunner === 'unittest') {
    return testRunner;
  }
  return testRunner === PYTEST
    ? pytestLabel(context)
    : `${testRunner}@${runnerVersion(context, testRunner)}`;
}

function mutationPytestOptions(context: ToolContext): string[] {
  const probe = probePytest(context);
  return [
    ...(probe?.xdist ? ['-n0'] : []),
    ...(context.project.testRunner === PYTEST ? [] : ['-o', UNITTEST_FILES]),
    ...(probe?.django ? ['-o', 'django_find_project=false'] : []),
  ];
}

function inheritedAddopts(context: ToolContext): string | undefined {
  return typeof context.pytestAddopts === 'string' ? context.pytestAddopts : undefined;
}

export function mutmutPytestEnvironment(
  context: ToolContext,
  ignored: readonly string[] = [],
): Record<string, string> {
  const inherited = inheritedAddopts(context);
  const pinned = pinnedEnvironmentAddopts(inherited)['PYTEST_ADDOPTS'] ?? inherited;
  const options = [
    pinned,
    ...mutationPytestOptions(context),
    ...ignored.map((file) => `--ignore=${file}`),
  ].filter(Boolean);
  return options.length === 0 || options.join(' ') === inherited
    ? {}
    : { PYTEST_ADDOPTS: options.join(' ') };
}

export function pytestCommand(context: ToolContext): string[] {
  const probe = probePytest(context);
  if (probe === undefined) {
    throw environmentError(
      `pytest is used by this project but cannot be imported in the ${context.launcher.description} environment: install it there, or set "python.testRunner" to "unittest"`,
      TROUBLESHOOTING_ANCHORS.pythonToolMissing,
    );
  }
  return [
    PYTEST_SCRIPT,
    '-q',
    '-o',
    `cache_dir=${path.join(context.reportRoot, 'pytest-cache')}`,
    ...(probe.coverage ? ['--no-cov'] : []),
    ...(probe.xdist ? ['-n0'] : []),
    '--continue-on-collection-errors',
    `--junitxml=${path.join(context.reportRoot, JUNIT_REPORT)}`,
    '-o',
    'junit_family=xunit1',
    '-o',
    'junit_duration_report=call',
    ...pinnedPytestArguments(context.projectRoot, probe, projectRetries(context)),
  ];
}

export function testEnvironment(context: ToolContext): Record<string, string> {
  return context.project.testRunner === PYTEST
    ? {
        ...pinnedEnvironmentAddopts(inheritedAddopts(context)),
        ...(projectRetries(context) === undefined ? {} : { [CONFIG_RETRIES_ENVIRONMENT]: '1' }),
      }
    : {};
}

function unittestCommand(context: ToolContext): string[] {
  const timed = [UNITTEST_SCRIPT, path.join(context.reportRoot, JUNIT_REPORT), 'discover'];
  const directory = ROOT_TEST_DIRECTORIES.find((name) => startDirectory(context.projectRoot, name));
  if (directory === undefined) {
    return timed;
  }
  const packaged = existsSync(path.join(context.projectRoot, directory, '__init__.py'));
  return [...timed, '-s', directory, ...(packaged ? ['-t', '.'] : [])];
}

function requireRunner(context: ToolContext, runner: string): void {
  if (runnerVersion(context, runner) === 'missing') {
    throw environmentError(
      `${String(RUNNER_DISTRIBUTIONS[runner])} runs the tests of this project but is not installed in the ${context.launcher.description} environment: install it there, or set "python.testRunner" to the runner the tests use`,
      TROUBLESHOOTING_ANCHORS.pythonToolMissing,
    );
  }
}

function djangoCommand(context: ToolContext): string[] {
  if (readDjangoScript(context.projectRoot) === undefined) {
    throw environmentError(
      `the tests run with Django's manage.py test, but there is no manage.py at ${path.join(context.projectRoot, DJANGO_SCRIPT)} or one directory below it: add it there, or set "python.testRunner" to the runner the tests use`,
      TROUBLESHOOTING_ANCHORS.pythonToolMissing,
    );
  }
  requireRunner(context, DJANGO);
  return [DJANGO_SCRIPT, 'test', '--noinput'];
}

export function testDirectory(context: ToolContext): string {
  const found =
    context.project.testRunner === DJANGO ? readDjangoScript(context.projectRoot) : undefined;
  return found?.directory ?? context.projectRoot;
}

function nose2Command(context: ToolContext): string[] {
  requireRunner(context, NOSE2);
  return ['-m', NOSE2];
}

const COMMANDS: Readonly<Record<string, (context: ToolContext) => string[]>> = {
  pytest: pytestCommand,
  unittest: unittestCommand,
  django: djangoCommand,
  nose2: nose2Command,
};

export function testCommand(context: ToolContext): string[] {
  const command = COMMANDS[context.project.testRunner];
  if (command === undefined) {
    throw new Error(`Unknown test runner: ${context.project.testRunner}`);
  }
  return command(context);
}

export function testsRan({ status, stderr }: Pick<SpawnResult, 'status' | 'stderr'>): boolean {
  return status !== NO_TESTS_EXIT && !/^Ran 0 tests?\b/m.test(stderr);
}
