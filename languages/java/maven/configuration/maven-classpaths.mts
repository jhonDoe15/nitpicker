import { textOf } from '../../../../shared/values/readers.mts';

export type MavenDependency = {
  readonly groupId: string;
  readonly artifactId: string;
  readonly type: string;
  readonly scope: string;
  readonly file: string;
  readonly classifier?: string;
};
type ModuleOutputs = { readonly testOutputDirectory: string; readonly outputDirectory: string };
export type ModuleClasspaths = {
  readonly mainCompile: string[];
  readonly mainRuntime: string[];
  readonly testCompile: string[];
  readonly testRuntime: string[];
};

const SCOPES = new Set(['compile', 'provided', 'runtime', 'test', 'system']);
const MAIN_COMPILE_SCOPES = new Set(['compile', 'provided', 'system']);
const MAIN_RUNTIME_SCOPES = new Set([...MAIN_COMPILE_SCOPES, 'runtime']);
const TEST_COMPILE_SCOPES = new Set([...MAIN_COMPILE_SCOPES, 'test']);
const CLASSIFIED_SCOPE = 5;
const SCOPE_POSITIONS = [CLASSIFIED_SCOPE, 4];

export function parseDependencyList(text: string): MavenDependency[] {
  return text
    .split(/\r?\n/u)
    .map((line) =>
      line
        .trim()
        .replace(/ -- module .*$/u, '')
        .replace(/ \(optional\)$/u, ''),
    )
    .flatMap((line): MavenDependency[] => {
      const parts = line.split(':');
      const index = SCOPE_POSITIONS.find(
        (position) => SCOPES.has(parts[position] ?? '') && position < parts.length - 1,
      );
      return index === undefined
        ? []
        : [
            {
              groupId: textOf(parts[0]),
              artifactId: textOf(parts[1]),
              type: textOf(parts[2]),
              scope: textOf(parts[index]),
              file: parts.slice(index + 1).join(':'),
              ...(index === CLASSIFIED_SCOPE ? { classifier: textOf(parts[3]) } : {}),
            },
          ];
    });
}

function filesIn(dependencies: readonly MavenDependency[], scopes: ReadonlySet<string>): string[] {
  return dependencies.filter((entry) => scopes.has(entry.scope)).map((entry) => entry.file);
}

export function moduleClasspaths(
  module: ModuleOutputs,
  dependencies: readonly MavenDependency[],
): ModuleClasspaths {
  return {
    mainCompile: filesIn(dependencies, MAIN_COMPILE_SCOPES),
    mainRuntime: filesIn(dependencies, MAIN_RUNTIME_SCOPES),
    testCompile: filesIn(dependencies, TEST_COMPILE_SCOPES),
    testRuntime: [
      module.testOutputDirectory,
      module.outputDirectory,
      ...dependencies.map((entry) => entry.file),
    ],
  };
}
