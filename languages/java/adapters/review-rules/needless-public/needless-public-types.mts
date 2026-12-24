import { readFileSync } from 'node:fs';
import path from 'node:path';
import { NEEDLESS_PUBLIC_RULE, TEST_ONLY_TOOL } from '../../../catalog/rules/review-rule-names.mts';
import { outerClass as untypedOuterClass } from '../../../ingest/class-names.mts';
import {
  allowedForm as untypedAllowedForm,
  messageFields as untypedMessageFields,
} from '../../../../../shared/policy.mts';
import {
  blankComments as untypedBlankComments,
  blankLiterals as untypedBlankLiterals,
  packageOf as untypedPackageOf,
  pathInside as untypedPathInside,
  sourceFilesUnder as untypedSourceFilesUnder,
} from '../java-sources.mts';
import { readProjectTexts, type ProjectText } from '../project-texts.mts';
import type { SourceListing } from '../review-types.mts';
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

const outerClass: (className: string) => string = untypedOuterClass;
const allowedForm: (text: string) => string = untypedAllowedForm;
const messageFields: (
  message: string,
  values: Readonly<Record<string, string>>,
) => Readonly<Record<string, unknown>> = untypedMessageFields;
const pathInside: (base: string, relative: string) => string = untypedPathInside;
const sourceFilesUnder: (
  root: string,
  extensions: readonly string[],
  options?: SourceListing,
) => string[] = untypedSourceFilesUnder;
const blankComments: (text: string) => string = untypedBlankComments;
const blankLiterals: (text: string) => string = untypedBlankLiterals;
const packageOf: (text: string) => string = untypedPackageOf;

const MESSAGE = `Public type {name} is only used in its own package. ${allowedForm('Declare it package-private.')} A caller outside this build is not seen.`;
const APPLICATION = 'org.springframework.boot.autoconfigure.SpringBootApplication';
const MODULE_DESCRIPTOR = 'module-info.java';
const EXPORTED = /^\s*exports\s+([\w.]+)/gmu;
const SKIPPED = new Set(['.git', '.gradle', 'node_modules']);
const GENERATED = /^\.\.(?:\/|$)|(?:^|\/)build(?:\/|$)/u;

function codeFilesUnder(folder: string): string[] {
  return sourceFilesUnder(folder, ['.java', '.kt'], { skipped: SKIPPED, includeIgnored: true });
}

function relativeTo(projectRoot: string, file: string): string {
  return path.relative(projectRoot, file).replaceAll('\\', '/');
}

function sourcesOf(projectRoot: string, project: ReadProject): Source[] {
  return project.sourceRoots
    .filter((root) => !GENERATED.test(root))
    .flatMap((root) => codeFilesUnder(pathInside(projectRoot, root)))
    .filter((file) => file.endsWith('.java'))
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
      resourceRoots: project.resourceRoots ?? [],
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
  for (const { mainEdges, testEdges } of projects) {
    for (const [edges, isMain] of [
      [mainEdges, true],
      [testEdges, false],
    ] as const) {
      for (const edge of edges) {
        const source = outerClass(edge.source);
        const target = outerClass(edge.target);
        if (!samePackage(source, target)) {
          outside.add(target);
        } else if (isMain && source !== target) {
          inside.add(target);
        }
      }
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
