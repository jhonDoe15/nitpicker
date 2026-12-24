import {
  TEST_ONLY_TOOL,
  TEST_ONLY_RULE,
  TEST_ONLY_EXCEPTION_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { existsSync, readFileSync } from 'node:fs';
import { outerClass as untypedOuterClass } from '../../../ingest/class-names.mts';
import { parseJdeps } from '../../metrics/java-coupling.mts';
import type { CouplingEdge } from '../../metrics/java-coupling-types.mts';
import { exceptionText as untypedExceptionText } from '../../../../../shared/rules/exceptions.mts';
import {
  EXCEPTION_HINT,
  allowedForm as untypedAllowedForm,
  messageFields as untypedMessageFields,
} from '../../../../../shared/policy.mts';
import { pathInside as untypedPathInside } from '../java-sources.mts';
import { isNamedElsewhere, readProjectTexts, type TextProject } from '../project-texts.mts';
import { readDeclarations } from '../source-declarations.mts';
import {
  classKey,
  mainUsages,
  type Resolve,
  type UsageProject,
  type Usages,
} from './test-only-usage.mts';
import { isScannedSubtype, scannedSubtypes } from './scanned-subtypes.mts';
import { classpathAnnotations } from '../../../builds/jar-annotations/classpath-annotations.mts';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { completeProjects } from '../../typed/complete-projects.mts';

export type ReportProject = {
  readonly reportRoot: string;
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly kotlinSourceRoots?: readonly string[] | undefined;
  readonly resourceRoots?: readonly string[] | undefined;
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly kotlinTestSourceRoots?: readonly string[] | undefined;
};

export type ReadProject = ReportProject &
  TextProject &
  UsageProject & {
    readonly publishes: boolean;
    readonly runtimeModules: readonly string[] | undefined;
    readonly classpath: readonly string[];
    readonly testEdges: readonly CouplingEdge[];
  };

type DeclaredProject = ReadProject & {
  readonly declarations: ReturnType<typeof readDeclarations>;
  readonly hasEntryPoint: boolean;
};

type Candidate = {
  readonly file: string;
  readonly className: string;
  readonly line: number;
};

type TestOnlyFinding = JavaFinding & { readonly location: { readonly line: number } };

const outerClass: (className: string) => string = untypedOuterClass;
const exceptionText: (rule: string, file: string) => string = untypedExceptionText;
const allowedForm: (text: string) => string = untypedAllowedForm;
const messageFields: (
  message: string,
  values: Readonly<Record<string, string>>,
) => Readonly<Record<string, unknown>> = untypedMessageFields;
const pathInside: (base: string, relative: string) => string = untypedPathInside;

const REPORTS = ['jdeps.txt', 'jdeps-classes.txt', 'jdeps-test.txt'];
const MESSAGE = `Class {name} is only used by tests: no production code or project file names it. ${allowedForm('Move it to the test sources, or use it from production code.')} A framework may still load it by name or by scanning, so check that first. ${EXCEPTION_HINT}`;

function readProject(project: ReportProject): ReadProject {
  function report(name: string): string {
    return readFileSync(pathInside(project.reportRoot, name), 'utf8');
  }
  const manifestFile = pathInside(project.reportRoot, 'manifest.json');
  const manifest: unknown = existsSync(manifestFile)
    ? JSON.parse(readFileSync(manifestFile, 'utf8'))
    : {};
  const runtime = fieldOf(manifest, 'runtimeModules');
  return {
    ...project,
    kotlinSourceRoots: project.kotlinSourceRoots ?? [],
    resourceRoots: project.resourceRoots ?? [],
    publishes: fieldOf(manifest, 'published') === true,
    runtimeModules: Array.isArray(runtime) ? textsOf(runtime) : undefined,
    classpath: textsOf(fieldOf(manifest, 'springClasspath')),
    classes: report('jdeps-classes.txt').split(/\r?\n/u).filter(Boolean),
    mainEdges: parseJdeps(report('jdeps.txt')),
    testEdges: parseJdeps(report('jdeps-test.txt')),
  };
}

export function readCompleteProjects(projects: readonly ReportProject[]): ReadProject[] {
  return completeProjects(projects, REPORTS).map(readProject);
}

export function ownersOf(projects: readonly UsageProject[]): Map<string, string[]> {
  const declared = projects.flatMap(({ classes, qualifier }) =>
    [...new Set(classes.map(outerClass))].map((name) => ({ name, qualifier })),
  );
  return new Map(
    [...Map.groupBy(declared, ({ name }) => name)].map(([name, entries]) => [
      name,
      entries.map(({ qualifier }) => qualifier),
    ]),
  );
}

export function resolver(owners: ReadonlyMap<string, readonly string[]>): Resolve {
  return (target, qualifier) => {
    const found = owners.get(outerClass(target)) ?? [];
    if (found.includes(qualifier)) {
      return classKey(qualifier, outerClass(target));
    }
    return found.length === 1 ? classKey(String(found[0]), outerClass(target)) : undefined;
  };
}

export function testUsages(projects: readonly ReadProject[], resolve: Resolve): Set<string> {
  return new Set(
    projects
      .flatMap((project) =>
        project.testEdges.map(({ target }) => resolve(target, project.qualifier)),
      )
      .filter((resolved) => resolved !== undefined),
  );
}

function withDeclarations(projectRoot: string, project: ReadProject): DeclaredProject {
  const declarations = readDeclarations(projectRoot, [
    ...project.sourceRoots,
    ...project.kotlinSourceRoots,
  ]);
  return {
    ...project,
    declarations,
    hasEntryPoint: [...declarations.values()].some(({ entryPoint }) => entryPoint),
  };
}

function finding({ file, className, line }: Candidate): TestOnlyFinding {
  const exception = exceptionText(TEST_ONLY_EXCEPTION_RULE, file);
  return {
    tool: TEST_ONLY_TOOL,
    rule: TEST_ONLY_RULE,
    path: file,
    identity: `class:${className}`,
    symbol: className,
    location: { line },
    ...messageFields(MESSAGE, { name: className, exception }),
    classification: 'enforceable',
  };
}

export function unusedKeys(
  read: readonly ReadProject[],
  resolve: Resolve,
  unused: (usages: Usages) => string[],
): { readonly keys: string[]; readonly applications: ReadonlySet<string> } {
  const usages = mainUsages(read, resolve);
  const keys = unused(usages);
  const { metas } =
    keys.length === 0
      ? { metas: new Map() }
      : classpathAnnotations(read.flatMap(({ classpath }) => classpath));
  if (metas.size === 0) {
    return { keys, applications: usages.applications };
  }
  const wider = mainUsages(read, resolve, metas);
  return { keys: unused(wider), applications: wider.applications };
}

function candidates(projectRoot: string, read: readonly ReadProject[]): Candidate[] {
  const resolve = resolver(ownersOf(read));
  const tested = testUsages(read, resolve);
  function unused(usages: Usages): string[] {
    return [...tested].filter((key) => !(usages.production.has(key) || usages.wired.has(key)));
  }
  const { keys, applications } = unusedKeys(read, resolve, unused);
  const involved = new Set(keys.map((key) => key.split('\0')[0]));
  const byQualifier = new Map(
    read
      .filter((project) => involved.has(project.qualifier))
      .map((project): [string, DeclaredProject] => [
        project.qualifier,
        withDeclarations(projectRoot, project),
      ]),
  );
  function isLibrary(project: DeclaredProject): boolean {
    return project.publishes && !project.hasEntryPoint && !applications.has(project.qualifier);
  }
  return keys
    .map((key) => ({
      project: byQualifier.get(key.split('\0')[0] ?? ''),
      className: key.split('\0')[1] ?? '',
    }))
    .filter(({ project }) => project === undefined || !isLibrary(project))
    .flatMap(({ project, className }) => {
      const declared = project?.declarations.get(className);
      return declared === undefined || declared.entryPoint
        ? []
        : [{ file: declared.file, className, line: declared.line }];
    });
}

export function readTestOnlyClassFindings(
  projectRoot: string,
  {
    projects,
    unseenModules,
  }: { readonly projects: readonly ReportProject[]; readonly unseenModules: boolean },
  read: readonly ReadProject[] = readCompleteProjects(projects),
): TestOnlyFinding[] {
  if (unseenModules || read.length === 0) {
    return [];
  }
  const found = candidates(projectRoot, read);
  if (found.length === 0) {
    return [];
  }
  const texts = readProjectTexts(projectRoot, read);
  const scanned = scannedSubtypes(texts);
  return found
    .filter(
      (candidate) => !(isNamedElsewhere(texts, candidate) || isScannedSubtype(scanned, candidate)),
    )
    .map(finding)
    .toSorted(
      (left, right) =>
        left.path.localeCompare(right.path) || left.location.line - right.location.line,
    );
}
