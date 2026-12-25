import { readFileSync, statSync } from 'node:fs';
import { testResourceRoots } from '../spring/spring-profiles.mts';
import { hash as untypedHash } from '../../../../shared/rules/finding-parts.mts';
import {
  FRAMEWORK_BRIDGE,
  classifyTestRuntime,
  testRuntimeReport,
} from '../../../../shared/rules/test-runtime/classify.mts';
import { evaluateTestRuntime } from '../../../../shared/rules/test-runtime/evaluate.mts';
import {
  TEST_RUNTIME_ANALYZER,
  isEndToEndPath,
} from '../../../../shared/rules/test-runtime/scope.mts';
import { pathInside as untypedPathInside } from '../review-rules/java-sources.mts';
import { readDeclarations } from '../review-rules/source-declarations.mts';
import { readTestGraph, type TestProject } from './test-graph.mts';
import {
  isAbstract as untypedIsAbstract,
  namesMainResource,
  namesProductionCode,
  type ResourceRoots,
} from './test-sources.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { required } from '../../../../shared/values/required.mts';
import { callUntyped, findingsOf, type JavaFinding } from '../typed/java-values.mts';
import { completeProjects } from '../typed/complete-projects.mts';

type Judged = {
  readonly node: string;
  readonly file: string;
  readonly sourceHash: string;
  readonly namesProduction: boolean;
  readonly namesMainResource: boolean;
};

const hash: (text: string) => string = untypedHash;
const pathInside: (root: string, file: string) => string = untypedPathInside;
const isAbstract: (text: string, simple: string, options: { kotlinOpen?: true }) => boolean =
  untypedIsAbstract;
const isEndToEnd: (file: string) => boolean = isEndToEndPath;

const REPORTS = ['jdeps-classes.txt', 'jdeps-test.txt'];

function testRoots(project: TestProject): string[] {
  return [...(project.testSourceRoots ?? []), ...(project.kotlinTestSourceRoots ?? [])];
}

function resourceRootsOf(projectRoot: string, project: TestProject): ResourceRoots {
  return {
    main: project.resourceRoots ?? [],
    test: testResourceRoots(testRoots(project)),
    isFile: (file) => isRegularFile(projectRoot, file),
  };
}

function isRegularFile(projectRoot: string, file: string): boolean {
  try {
    return statSync(pathInside(projectRoot, file), { throwIfNoEntry: false })?.isFile() === true;
  } catch {
    return false;
  }
}

function declaredTests(
  projectRoot: string,
  projects: readonly TestProject[],
  {
    declaring,
    productionNames,
  }: { declaring: ReadonlySet<string>; productionNames: ReadonlySet<string> },
): Judged[] {
  return projects
    .map((project) => ({
      project,
      nodes: [...declaring].filter((node) => node.startsWith(`${project.qualifier}\0`)),
    }))
    .filter(({ nodes }) => nodes.length > 0)
    .flatMap(({ project, nodes }) => {
      const resources = resourceRootsOf(projectRoot, project);
      const declarations = readDeclarations(projectRoot, testRoots(project));
      return nodes.map((node) => {
        const className = node.slice(project.qualifier.length + 1);
        return { node, className, resources, declared: declarations.get(className) };
      });
    })
    .flatMap(({ node, className, resources, declared }) => {
      if (declared === undefined) {
        return [];
      }
      const text = readFileSync(pathInside(projectRoot, declared.file), 'utf8');
      const simple = className.slice(className.lastIndexOf('.') + 1);
      return isAbstract(text, simple, { kotlinOpen: true })
        ? []
        : [
            {
              node,
              file: declared.file,
              sourceHash: hash(text),
              namesProduction: namesProductionCode(text, productionNames),
              namesMainResource: namesMainResource(text, resources),
            },
          ];
    });
}

function isJudged({ file, namesProduction, namesMainResource }: Judged): boolean {
  return !(isEndToEnd(file) || namesProduction || namesMainResource);
}

function findingsByFile(
  report: unknown,
  judged: readonly Judged[],
): { test: string; category: unknown; sourceHash: string }[] {
  const judgedAt = Map.groupBy(judged, ({ node }) => node);
  const files = new Map(
    listOf(fieldOf(report, 'findings')).flatMap((finding) => {
      const tests = judgedAt.get(textOf(fieldOf(finding, 'test')));
      const category = fieldOf(finding, 'category');
      return required(tests, 'judged test of a finding').map(
        ({ file, sourceHash }) => [file, { test: file, category, sourceHash }] as const,
      );
    }),
  );
  return [...files.values()].toSorted((left, right) => left.test.localeCompare(right.test));
}

export function readTestRuntimeFindings(
  projectRoot: string,
  { projects }: { projects: readonly TestProject[] },
): JavaFinding[] {
  const complete = completeProjects(projects, REPORTS);
  if (complete.length === 0) {
    return [];
  }
  const graph = readTestGraph(complete);
  const declared = declaredTests(projectRoot, complete, graph);
  const judged = declared.filter(isJudged);
  const excluded = declared.filter((test) => !isJudged(test)).map(({ node }) => node);
  if (declared.length === 0) {
    return [];
  }
  const report: unknown = callUntyped(testRuntimeReport, {
    tests: judged.map(({ node }) => node).toSorted(),
    excluded,
    classify: (node: string) =>
      callUntyped(classifyTestRuntime, node, {
        edges: graph.edges,
        isProduction: graph.isProduction,
        bridgesOf: graph.bridgesOf,
        bridgeCategory: FRAMEWORK_BRIDGE,
      }),
  });
  return findingsOf(
    callUntyped(
      evaluateTestRuntime,
      { summary: fieldOf(report, 'summary'), findings: findingsByFile(report, judged) },
      TEST_RUNTIME_ANALYZER,
    ),
  );
}
