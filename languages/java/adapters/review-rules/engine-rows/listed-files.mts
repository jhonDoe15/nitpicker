import {
  COPIED_CONSTANT_RULE,
  COPY_PASTED_TEST_RULE,
  ROUND_TRIP_RULE,
  SPRING_CONTEXT_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { constantFiles } from '../copied-constants/constant-files.mts';
import {
  type MainSourceOptions,
  pathInside,
  projectSourceFiles,
  sourceRootsOf,
  testFilesUnder,
} from '../java-sources.mts';

type Part = 'main' | 'test' | 'constants' | 'constant-tests' | 'round-trip-tests' | 'context-tests';
type Listed = {
  readonly path: string;
  readonly display: string;
  readonly part: Part;
  readonly module?: number;
};

const JAVA = '.java';
const WITHOUT_MAIN: ReadonlySet<string> = new Set([
  COPY_PASTED_TEST_RULE,
  COPIED_CONSTANT_RULE,
  SPRING_CONTEXT_RULE,
]);

export function ownFiles(projectRoot: string, options: MainSourceOptions, test: boolean): string[] {
  const { projects, kotlin, policy } = options;
  const files = projectSourceFiles(projectRoot, {
    projects,
    kotlin,
    exclude: policy?.exclude,
    test,
  });
  return [...files.keys()];
}

function testFiles(projectRoot: string, options: MainSourceOptions): string[] {
  const { projects, kotlin, policy } = options;
  return testFilesUnder(
    projectRoot,
    projects.flatMap((project) => sourceRootsOf(project, { kotlin, test: true })),
    { extensions: kotlin ? [JAVA, '.kt'] : [JAVA], exclude: policy?.exclude ?? [] },
  );
}

function testsByModule(
  projectRoot: string,
  { projects, policy }: MainSourceOptions,
): { file: string; module: number }[] {
  const seen = new Set<string>();
  return projects.flatMap((project, module) => {
    const roots = sourceRootsOf(project, { kotlin: false, test: true });
    const files = testFilesUnder(projectRoot, roots, {
      extensions: [JAVA],
      exclude: policy?.exclude ?? [],
    }).filter((file) => !seen.has(file));
    for (const file of files) {
      seen.add(file);
    }
    return files.map((file) => ({ file, module }));
  });
}

export function listedFiles(
  projectRoot: string,
  options: MainSourceOptions,
  rules: readonly string[],
): Listed[] {
  function listed(part: Part, files: readonly string[]): Listed[] {
    return files.map((file) => ({ path: pathInside(projectRoot, file), display: file, part }));
  }
  const constants = rules.includes(COPIED_CONSTANT_RULE)
    ? constantFiles(projectRoot, options)
    : { main: [], tests: [] };
  const main = rules.some((rule) => !WITHOUT_MAIN.has(rule))
    ? ownFiles(projectRoot, options, false)
    : [];
  const roundTripTests =
    rules.includes(ROUND_TRIP_RULE) && main.length > 0
      ? ownFiles(projectRoot, options, true).filter((file) => file.endsWith(JAVA))
      : [];
  const modules = rules.includes(SPRING_CONTEXT_RULE) ? testsByModule(projectRoot, options) : [];
  return [
    ...listed('main', main),
    ...listed('test', rules.includes(COPY_PASTED_TEST_RULE) ? testFiles(projectRoot, options) : []),
    ...listed('constants', constants.main),
    ...listed('constant-tests', constants.tests),
    ...listed('round-trip-tests', roundTripTests),
    ...modules.flatMap(({ file, module }) =>
      listed('context-tests', [file]).map((entry) => ({ ...entry, module })),
    ),
  ];
}
