import { evaluateTestRuntime } from '../../../../../../shared/rules/test-runtime/evaluate.mts';
import { textOf } from '../../../../../../shared/values/readers.mts';
import { analyzePythonTestRuntime } from '../python-test-runtime.mts';
import { JSON_NULL } from '../../typed/json-null.mts';
import type {
  ImportsByFile,
  ImportStatement,
  OtherModule,
  PythonModule,
} from '../../typed/python-graph-types.mts';

export type RuntimeOptions = {
  readonly pythonFiles: readonly string[];
  readonly testpaths: readonly string[];
  readonly django: boolean;
};
export type AnalyzeRequest = {
  readonly others: readonly OtherModule[];
  readonly modules?: readonly PythonModule[] | undefined;
  readonly imports?: ImportsByFile | undefined;
  readonly literals?: Readonly<Record<string, unknown>> | undefined;
  readonly runner?: string | undefined;
  readonly options?: RuntimeOptions | undefined;
};
type TestRuntimeReport = ReturnType<typeof analyzePythonTestRuntime>;
type FixtureEntry = { name: string; autouse: boolean; requests: readonly string[] };
const NO_MODULE = JSON_NULL;

function dotted(file: string): string {
  return file
    .replace(/\.py$/u, '')
    .replace(/\/__init__$/u, '')
    .replaceAll('/', '.');
}

function production(name: string): PythonModule {
  return { file: `src/${name.replaceAll('.', '/')}.py`, module: name, isPackage: false };
}

export function other(file: string, kind = 'test'): OtherModule {
  return { file, module: dotted(file), kind, inRoots: false };
}

export function absolute(moduleName: string, ...names: string[]): ImportStatement {
  return { level: 0, module: moduleName, names };
}

export function plain(...names: string[]): ImportStatement {
  return { level: 0, module: NO_MODULE, names };
}

export function relative(level: number, moduleName: string, ...names: string[]): ImportStatement {
  return { level, module: moduleName, names };
}

export function typeOnly(statement: ImportStatement): ImportStatement {
  return { ...statement, typeOnly: true };
}

export const OPTIONS: RuntimeOptions = {
  pythonFiles: ['test_*.py', '*_test.py'],
  testpaths: [],
  django: false,
};
export const SERVICE = production('app.service');
const CLIENT = production('app.client');

export function productionAt(file: string): PythonModule {
  return { file, module: dotted(file), isPackage: file.endsWith('__init__.py') };
}

export function scanned(found: Readonly<Record<string, unknown>> = {}): Record<string, unknown> {
  return { strings: [], plugins: [], fixtures: [], requests: [], marks: [], paths: [], ...found };
}

export function fixture(
  name: string,
  requests: readonly string[] = [],
  autouse = false,
): FixtureEntry {
  return { name, autouse, requests };
}

export function analyze({
  others,
  modules = [SERVICE, CLIENT],
  imports = {},
  literals = {},
  runner = 'pytest',
  options,
}: AnalyzeRequest): TestRuntimeReport {
  return analyzePythonTestRuntime({
    modules,
    others,
    imports,
    literals,
    options: options ?? OPTIONS,
    runner,
  });
}

export function categories(report: TestRuntimeReport): Record<string, string> {
  return Object.fromEntries(report.tests.map(({ test, category }) => [test, category]));
}

export function messageOf(rule: string): string {
  const found = evaluateTestRuntime(
    { findings: [{ test: 'any.py', category: rule }] },
    'test-runtime',
  ).find(({ classification }) => classification === 'enforceable');
  return textOf(found?.['message']);
}
