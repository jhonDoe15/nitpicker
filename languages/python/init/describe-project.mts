import { hasProjectFile } from '../../../core/init/support/inside-project.mts';
import { detectEnvironment } from '../adapters/execution/python-environment.mts';
import {
  detectFormatter,
  detectTypeCheckers,
  readProjectHints,
} from '../catalog/python-project.mts';
import { detectTestRunner } from '../adapters/execution/python-test-runner.mts';
import type { InitProject } from '../../../core/init/init-types.mts';
import { textOf } from '../../../shared/values/readers.mts';

const DEFAULT_TYPE_CHECKER = 'mypy';
const POETRY_TABLE = /^\s*\[tool\.poetry[\].]/mu;
const UV_TABLE = /^\s*\[tool\.uv[\].]/mu;
const PROJECT_TOOLS: readonly (readonly [string, (hints: string) => boolean])[] = [
  ['uv', (hints) => UV_TABLE.test(hints)],
  ['poetry', (hints) => POETRY_TABLE.test(hints)],
];
const FILE_TOOLS: readonly (readonly [string, string])[] = [['pdm', 'pdm.lock']];

const PIP = 'pip';
const PIP_ENVIRONMENTS: ReadonlySet<unknown> = new Set(['path', 'venv']);

function projectTool(projectRoot: string, hints: string): string {
  const environment = detectEnvironment(projectRoot).kind;
  if (!PIP_ENVIRONMENTS.has(environment)) {
    return textOf(environment);
  }
  const fromFile = FILE_TOOLS.find(([, file]) => hasProjectFile(projectRoot, file));
  const fromHints = PROJECT_TOOLS.find(([, declares]) => declares(hints));
  return fromFile?.[0] ?? fromHints?.[0] ?? PIP;
}

export function describePythonProject(projectRoot: string): InitProject {
  const hints = readProjectHints(projectRoot);
  const tool = projectTool(projectRoot, hints);
  const testRunner = textOf(detectTestRunner(projectRoot));
  const typeChecker = detectTypeCheckers(projectRoot)[0] ?? DEFAULT_TYPE_CHECKER;
  return {
    preset: 'python',
    family: 'python',
    tool,
    testRunner,
    typeChecker,
    notes: [],
    summary: ['Python', tool, testRunner, typeChecker, detectFormatter(projectRoot)].join(', '),
  };
}
