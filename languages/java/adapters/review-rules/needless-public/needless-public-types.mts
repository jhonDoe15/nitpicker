import { readFileSync } from 'node:fs';
import path from 'node:path';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { NEEDLESS_PUBLIC_RULE, TEST_ONLY_TOOL } from '../../../catalog/rules/review-rule-names.mts';
import { outerClass } from '../../../ingest/class-names.mts';
import { allowedForm, messageFields } from '../../../../../shared/policy.mts';
import { packageOf, pathInside, sourceFilesUnder } from '../java-sources.mts';
import type { ProjectText } from '../project-texts.mts';
import {
  readCompleteProjects,
  type ReadProject,
  type ReportProject,
} from '../test-only/test-only-classes.mts';
import { scannedSubtypes } from '../test-only/scanned-subtypes.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import {
  wholeBuild,
  wholeBuildFindings,
  type Declaration,
  type WholeBuild,
} from '../whole-build/whole-build.mts';
import { namedOutside } from './outside-names.mts';
import { frameworkShaped } from './framework-shapes.mts';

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
  const exposed = new Set(
    [...declarations.values()].filter(({ className }) => used.has(className)),
  );
  for (const { packageName, source } of exposed) {
    const signed = present(byPackage.get(packageName)).filter(({ simpleName }) =>
      source.signatures.has(simpleName),
    );
    for (const sibling of signed) {
      exposed.add(sibling);
    }
  }
  return new Set([...exposed].map(({ className }) => className));
}

function exportedPackages(projectRoot: string, projects: readonly ReadProject[]): Set<string> {
  return new Set(
    projects
      .flatMap((project) => project.sourceRoots)
      .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), [JAVA]))
      .filter((file) => path.basename(file) === MODULE_DESCRIPTOR)
      .flatMap((file) => firstGroups(readFileSync(file, 'utf8'), EXPORTED)),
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

function judged(build: WholeBuild): Declaration[] {
  const { projectRoot, projects: read } = build;
  const isApplication = build
    .sources()
    .some(({ hasMain, imports }) => hasMain || imports.includes(APPLICATION));
  if (!isApplication) {
    return [];
  }
  const all = build.declarations();
  const { outside, inside } = edgeUses(read);
  const texts = build.texts();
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
  options: Options,
  build: WholeBuild = wholeBuild(projectRoot, readCompleteProjects(options.projects)),
): Finding[] {
  return wholeBuildFindings(build, options, (read) => judged(read).map(finding));
}
