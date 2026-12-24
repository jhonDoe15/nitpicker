import { readFileSync } from 'node:fs';
import path from 'node:path';
import { NEEDLESS_PUBLIC_RULE, TEST_ONLY_TOOL } from '../../../catalog/rules/review-rule-names.mts';
import { outerClass as untypedOuterClass } from '../../../ingest/class-names.mts';
import {
  allowedForm as untypedAllowedForm,
  messageFields as untypedMessageFields,
} from '../../../../../shared/policy.mts';
import {
  pathInside as untypedPathInside,
  sourceFilesUnder as untypedSourceFilesUnder,
} from '../java-sources.mts';
import { readProjectTexts } from '../project-texts.mts';
import {
  readProject,
  type ReadProject,
  type ReportProject,
} from '../test-only/test-only-classes.mts';
import { scannedSubtypes } from '../test-only/scanned-subtypes.mts';
import { completeProjects } from '../../typed/complete-projects.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { parseSource, type DeclaredType, type ParsedSource } from './public-declarations.mts';
import { namedOutside, type TypeName } from './outside-names.mts';

type Source = ParsedSource & { readonly file: string; readonly project: ReadProject };
type Declaration = TypeName & { readonly source: Source; readonly type: DeclaredType };
type Finding = JavaFinding & { readonly location: { readonly line: number } };
type Options = {
  readonly projects: readonly (ReportProject & {
    readonly testSourceRoots?: readonly string[] | undefined;
    readonly kotlinTestSourceRoots?: readonly string[] | undefined;
  })[];
  readonly unseenModules: boolean;
};

const outerClass: (className: string) => string = untypedOuterClass;
const allowedForm: (text: string) => string = untypedAllowedForm;
const messageFields: (
  message: string,
  values: Readonly<Record<string, string>>,
) => Readonly<Record<string, unknown>> = untypedMessageFields;
const pathInside: (base: string, relative: string) => string = untypedPathInside;
const sourceFilesUnder: (root: string, extensions: readonly string[]) => string[] =
  untypedSourceFilesUnder;

const REPORTS = ['jdeps.txt', 'jdeps-classes.txt', 'jdeps-test.txt'];
const MESSAGE = `Public type {name} is only used in its own package. ${allowedForm('Declare it package-private.')} A caller outside this build is not seen.`;
const MODULE_DESCRIPTOR = 'module-info.java';
const EXPORTED = /^\s*exports\s+([\w.]+)/gmu;
const JDK_SUPERTYPES = new Set(
  (
    'Object Record Enum Throwable Exception RuntimeException Error IllegalArgumentException ' +
    'IllegalStateException Comparable Comparator Runnable Callable Supplier Function ' +
    'BiFunction Consumer BiConsumer Predicate Iterable Iterator AutoCloseable Closeable ' +
    'Serializable Cloneable'
  ).split(' '),
);
const JDK_PACKAGE = /^javax?\./u;

function sourcesOf(projectRoot: string, project: ReadProject): Source[] {
  return project.sourceRoots
    .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), ['.java']))
    .map((file) => ({
      ...parseSource(readFileSync(file, 'utf8')),
      file: path.relative(projectRoot, file).replaceAll('\\', '/'),
      project,
    }));
}

function declarationsOf(sources: readonly Source[]): Declaration[] {
  return sources.flatMap((source) =>
    source.types.map((type) => ({
      className: source.packageName === '' ? type.name : `${source.packageName}.${type.name}`,
      packageName: source.packageName,
      simpleName: type.name,
      source,
      type,
    })),
  );
}

function frameworkShaped(declarations: readonly Declaration[]): Set<string> {
  const ownNames = new Set(declarations.map(({ className }) => className));
  const bySimple = Map.groupBy(declarations, ({ simpleName }) => simpleName);
  const foreign = new Set<string>();
  function isForeign(supertype: string, { source }: Declaration): boolean {
    const imported = source.imports.find((name) => name.endsWith(`.${supertype}`));
    if (imported !== undefined && !ownNames.has(imported)) {
      return !(JDK_PACKAGE.test(imported) && JDK_SUPERTYPES.has(supertype));
    }
    const own = bySimple.get(supertype);
    return own === undefined
      ? !JDK_SUPERTYPES.has(supertype)
      : own.some(({ className }) => foreign.has(className));
  }
  let size = -1;
  while (size < foreign.size) {
    size = foreign.size;
    for (const declaration of declarations) {
      if (declaration.type.supertypes.some((name) => isForeign(name, declaration))) {
        foreign.add(declaration.className);
      }
    }
  }
  return foreign;
}

function testRoots(projects: Options['projects']): string[] {
  return projects.flatMap((project) => [
    ...(project.testSourceRoots ?? []),
    ...(project.kotlinTestSourceRoots ?? []),
  ]);
}

function edgeUses(projects: readonly ReadProject[]): {
  readonly outside: Set<string>;
  readonly inside: Set<string>;
} {
  const outside = new Set<string>();
  const inside = new Set<string>();
  const edges = projects.flatMap(({ mainEdges, testEdges }) => [...mainEdges, ...testEdges]);
  for (const edge of edges) {
    const source = outerClass(edge.source);
    const target = outerClass(edge.target);
    const samePackage =
      source.slice(0, source.lastIndexOf('.')) === target.slice(0, target.lastIndexOf('.'));
    if (source !== target) {
      (samePackage ? inside : outside).add(target);
    }
  }
  return { outside, inside };
}

function exposedBySignature(
  declarations: ReadonlyMap<string, Declaration>,
  used: ReadonlySet<string>,
): Set<string> {
  const byPackage = Map.groupBy(declarations.values(), ({ packageName }) => packageName);
  const exposed = new Set([...used].filter((name) => declarations.has(name)));
  for (const name of exposed) {
    const declaration = declarations.get(name);
    for (const sibling of byPackage.get(declaration?.packageName ?? '') ?? []) {
      if (declaration?.source.signatures.has(sibling.simpleName) === true) {
        exposed.add(sibling.className);
      }
    }
  }
  return exposed;
}

function exportedPackages(projectRoot: string, projects: readonly ReadProject[]): Set<string> {
  return new Set(
    projects
      .flatMap((project) => project.sourceRoots)
      .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), ['.java']))
      .filter((file) => path.basename(file) === MODULE_DESCRIPTOR)
      .flatMap((file) => [...readFileSync(file, 'utf8').matchAll(EXPORTED)])
      .map((match) => match[1] ?? ''),
  );
}

function finding({ source, type, className }: Declaration): Finding {
  return {
    tool: TEST_ONLY_TOOL,
    rule: NEEDLESS_PUBLIC_RULE,
    path: source.file,
    identity: `class:${className}`,
    symbol: className,
    location: { line: type.line },
    ...messageFields(MESSAGE, { name: className }),
    classification: 'descriptive',
  };
}

function judged(
  projectRoot: string,
  read: readonly ReadProject[],
  tests: readonly string[],
): Declaration[] {
  const sources = read.flatMap((project) => sourcesOf(projectRoot, project));
  const all = declarationsOf(sources);
  const isApplication = sources.some(
    ({ hasMain, imports }) =>
      hasMain || imports.includes('org.springframework.boot.autoconfigure.SpringBootApplication'),
  );
  if (!isApplication) {
    return [];
  }
  const { outside, inside } = edgeUses(read);
  const texts = readProjectTexts(
    projectRoot,
    read.map((project) => ({
      ...project,
      kotlinSourceRoots: [...(project.kotlinSourceRoots ?? []), ...tests],
      resourceRoots: project.resourceRoots ?? [],
    })),
  );
  const byName = new Map(all.map((declaration) => [declaration.className, declaration]));
  const used = new Set([...outside, ...namedOutside(texts, byName)]);
  const annotated = all.filter(({ source }) => source.annotated).map(({ className }) => className);
  const exposed = exposedBySignature(byName, new Set([...used, ...annotated]));
  const foreign = frameworkShaped(all);
  const scanned = scannedSubtypes(texts);
  const exported = exportedPackages(projectRoot, read);
  return all.filter(
    ({ className, packageName, simpleName, source, type }) =>
      type.isPublic &&
      inside.has(className) &&
      !exposed.has(className) &&
      !foreign.has(className) &&
      !scanned.has(simpleName) &&
      !exported.has(packageName) &&
      !source.project.publishes &&
      !source.annotated &&
      !source.hasMain &&
      !source.reflectable,
  );
}

export function readNeedlessPublicTypeFindings(
  projectRoot: string,
  { projects, unseenModules }: Options,
): Finding[] {
  const complete = completeProjects(projects, REPORTS);
  if (unseenModules || complete.length < projects.length) {
    return [];
  }
  const read = complete.map(readProject);
  return judged(projectRoot, read, testRoots(projects))
    .map(finding)
    .toSorted(
      (left, right) =>
        left.path.localeCompare(right.path) || left.location.line - right.location.line,
    );
}
