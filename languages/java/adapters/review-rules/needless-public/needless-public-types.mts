import { readFileSync } from 'node:fs';
import path from 'node:path';
import { NEEDLESS_PUBLIC_RULE, TEST_ONLY_TOOL } from '../../../catalog/rules/review-rule-names.mts';
import { outerClass } from '../../../ingest/class-names.mts';
import { allowedForm, messageFields } from '../../../../../shared/policy.mts';
import {
  blankComments,
  blankLiterals,
  packageOf,
  pathInside,
  sourceFilesUnder,
} from '../java-sources.mts';
import { readProjectTexts, testRootsOf, type ProjectText } from '../project-texts.mts';
import { ownFilesOf } from '../../../builds/paths/module-path.mts';
import {
  readCompleteProjects,
  type ReadProject,
  type ReportProject,
} from '../test-only/test-only-classes.mts';
import { scannedSubtypes } from '../test-only/scanned-subtypes.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { parseSource, type DeclaredType, type ParsedSource } from './public-declarations.mts';
import { namedOutside, type TypeName } from './outside-names.mts';
import { frameworkShaped } from './framework-shapes.mts';

type Source = ParsedSource & { readonly file: string; readonly project: ReadProject };
type Declaration = TypeName & { readonly source: Source; readonly type: DeclaredType };
type Finding = JavaFinding & { readonly location: { readonly line: number } };
type Options = {
  readonly projects: readonly ReportProject[];
  readonly unseenModules: boolean;
};

const MESSAGE = `Public type {name} is only used in its own package. ${allowedForm('Declare it package-private.')} A caller outside this build is not seen.`;
const JAVA = '.java';
const APPLICATION = 'org.springframework.boot.autoconfigure.SpringBootApplication';
const MODULE_DESCRIPTOR = 'module-info.java';
const EXPORTED = /^\s*exports\s+([\w.]+)/gmu;
const SKIPPED = new Set(['.git', '.gradle', 'node_modules']);
const GENERATED = /^\.\.(?:\/|$)|(?:^|\/)build(?:\/|$)/u;

function codeFilesUnder(folder: string): string[] {
  return sourceFilesUnder(folder, [JAVA, '.kt'], { skipped: SKIPPED, includeIgnored: true });
}

function relativeTo(projectRoot: string, file: string): string {
  return path.relative(projectRoot, file).replaceAll('\\', '/');
}

function sourcesOf(projectRoot: string, project: ReadProject): Source[] {
  return project.sourceRoots
    .filter((root) => !GENERATED.test(root))
    .flatMap((root) =>
      codeFilesUnder(pathInside(projectRoot, root)).filter(
        ownFilesOf(projectRoot, root, testRootsOf(project)),
      ),
    )
    .filter((file) => file.endsWith(JAVA))
    .map((file) => ({
      ...parseSource(readFileSync(file, 'utf8')),
      file: relativeTo(projectRoot, file),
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

function allTexts(projectRoot: string, read: readonly ReadProject[]): ProjectText[] {
  const resources = readProjectTexts(
    projectRoot,
    read.map((project) => ({
      ...project,
      sourceRoots: [],
      kotlinSourceRoots: [],
    })),
  ).filter(({ code }) => code === undefined);
  const code = codeFilesUnder(path.resolve(projectRoot)).map((file) => {
    const raw = readFileSync(file, 'utf8');
    return {
      file: relativeTo(projectRoot, file),
      code: blankLiterals(raw),
      named: blankComments(raw),
    };
  });
  return [...resources, ...code];
}

function kotlinPackages(texts: readonly ProjectText[]): Set<string> {
  return new Set(
    texts.flatMap(({ file, code }) =>
      file.endsWith('.kt') && code !== undefined ? [packageOf(code)] : [],
    ),
  );
}

function samePackage(source: string, target: string): boolean {
  return source.slice(0, source.lastIndexOf('.')) === target.slice(0, target.lastIndexOf('.'));
}

function edgeUses(projects: readonly ReadProject[]): {
  readonly outside: Set<string>;
  readonly inside: Set<string>;
} {
  const outside = new Set<string>();
  const inside = new Set<string>();
  const uses = projects.flatMap(({ mainEdges, testEdges }) => [
    ...mainEdges.map((edge) => ({ edge, isMain: true })),
    ...testEdges.map((edge) => ({ edge, isMain: false })),
  ]);
  for (const { edge, isMain } of uses) {
    const source = outerClass(edge.source);
    const target = outerClass(edge.target);
    if (!samePackage(source, target)) {
      outside.add(target);
    } else if (isMain && source !== target) {
      inside.add(target);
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
  function signedSiblings(name: string): Declaration[] {
    const declaration = declarations.get(name);
    const siblings = byPackage.get(declaration?.packageName ?? '') ?? [];
    return siblings.filter(
      ({ simpleName }) => declaration?.source.signatures.has(simpleName) === true,
    );
  }
  for (const name of exposed) {
    for (const { className } of signedSiblings(name)) {
      exposed.add(className);
    }
  }
  return exposed;
}

function exportedPackages(projectRoot: string, projects: readonly ReadProject[]): Set<string> {
  return new Set(
    projects
      .flatMap((project) => project.sourceRoots)
      .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), [JAVA]))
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

function judged(projectRoot: string, read: readonly ReadProject[]): Declaration[] {
  const sources = read.flatMap((project) => sourcesOf(projectRoot, project));
  const all = declarationsOf(sources);
  const isApplication = sources.some(
    ({ hasMain, imports }) => hasMain || imports.includes(APPLICATION),
  );
  if (!isApplication) {
    return [];
  }
  const { outside, inside } = edgeUses(read);
  const texts = allTexts(projectRoot, read);
  const byName = new Map(all.map((declaration) => [declaration.className, declaration]));
  const used = new Set([...outside, ...namedOutside(texts, byName)]);
  const annotated = all.filter(({ source }) => source.annotated).map(({ className }) => className);
  const exposed = exposedBySignature(byName, new Set([...used, ...annotated]));
  const framework = frameworkShaped(all);
  const scanned = scannedSubtypes(texts);
  const unjudged = new Set([...exportedPackages(projectRoot, read), ...kotlinPackages(texts)]);
  return all.filter(
    ({ className, packageName, simpleName, source, type }) =>
      type.isPublic &&
      inside.has(className) &&
      !exposed.has(className) &&
      !framework.has(className) &&
      !scanned.has(simpleName) &&
      !unjudged.has(packageName) &&
      !source.project.publishes &&
      !source.annotated &&
      !source.hasMain &&
      !source.reflectable,
  );
}

export function readNeedlessPublicTypeFindings(
  projectRoot: string,
  { projects, unseenModules }: Options,
  read: readonly ReadProject[] = readCompleteProjects(projects),
): Finding[] {
  if (unseenModules || read.length < projects.length) {
    return [];
  }
  return judged(projectRoot, read)
    .map(finding)
    .toSorted(
      (left, right) =>
        left.path.localeCompare(right.path) || left.location.line - right.location.line,
    );
}
