import {
  TEST_ONLY_TOOL as COUPLING,
  UNUSED_CLASS_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { reachableFrom } from '../../../../../shared/lists/lists.mts';
import { EXCEPTION_HINT, allowedForm, messageFields } from '../../../../../shared/policy.mts';
import { exceptionText } from '../../../../../shared/rules/exceptions.mts';
import { outerClass } from '../../../ingest/class-names.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { libraryShaped } from '../needless-public/framework-shapes.mts';
import { scannedSubtypes } from '../test-only/scanned-subtypes.mts';
import {
  ownersOf,
  resolver,
  testUsages,
  unusedKeys,
  type ReadProject,
} from '../test-only/test-only-classes.mts';
import { classKey, type Resolve, type Usages } from '../test-only/test-only-usage.mts';
import {
  wholeBuildFindings,
  type Checked,
  type Declaration,
  type WholeBuild,
} from '../whole-build/whole-build.mts';
import { findsEveryClass, foundWithoutName } from './found-without-name.mts';
import { hasOnlyInertAnnotations } from './inert-annotations.mts';
import { unnamed } from './named-anywhere.mts';

type Finding = JavaFinding & { readonly location: { readonly line: number } };

const RULE = `${COUPLING}/${UNUSED_CLASS_RULE}`;
const MESSAGE = `Class {name} is not used: no code, test or project file names it. ${allowedForm('Delete it.')} Code outside this build is not seen. ${EXCEPTION_HINT}`;
const REGISTERED_BY_NAME =
  /^java\.(?!beans\.|net\.(?:URLStreamHandler|ContentHandler)|.*(?:ResourceBundle|Provider|Spi)$)|\.\w*Servlet$/u;

function finding({ className, source: { file }, type: { line } }: Declaration): Finding {
  return {
    tool: COUPLING,
    rule: UNUSED_CLASS_RULE,
    path: file,
    identity: `class:${className}`,
    symbol: className,
    location: { line },
    ...messageFields(MESSAGE, { name: className, exception: exceptionText(RULE, file) }),
    classification: 'enforceable',
  };
}

function modulesRunByApplications(
  projects: readonly ReadProject[],
  resolve: Resolve,
  entries: readonly string[],
): Set<string> {
  const uses = projects.flatMap(({ qualifier, mainEdges }) =>
    [...new Set(mainEdges.map(({ target }) => outerClass(target)))]
      .map((target) => resolve(target, qualifier)?.split('\0')[0])
      .filter((used) => used !== undefined)
      .map((used) => ({ qualifier, used })),
  );
  const links = [...new Map(uses.map((use) => [classKey(use.qualifier, use.used), use])).values()];
  return new Set(
    reachableFrom(entries, (from) =>
      links.flatMap(({ qualifier, used }) => (qualifier === from ? [used] : [])),
    ),
  );
}

function declaredOnce(build: WholeBuild): Declaration[] {
  const owners = ownersOf(build.projects);
  return build.declarations().filter(({ className, source }) => {
    const [first, second] = owners.get(className) ?? [];
    return first === source.project.qualifier && second === undefined;
  });
}

function removable(build: WholeBuild): Declaration[] {
  const shaped = libraryShaped(build.declarations(), (supertype) =>
    REGISTERED_BY_NAME.test(supertype),
  );
  return declaredOnce(build).filter(
    ({ className, source, type }) =>
      !source.hasMain &&
      !(source.project.publishes && type.isPublic) &&
      !shaped.has(className) &&
      hasOnlyInertAnnotations(source),
  );
}

function keyOf({ className, source }: Declaration): string {
  return classKey(source.project.qualifier, className);
}

function unusedDeclarations(build: WholeBuild): Declaration[] {
  const { projects } = build;
  const resolve = resolver(ownersOf(projects));
  const tested = testUsages(projects, resolve);
  const candidates = removable(build);
  const entries = build
    .sources()
    .flatMap(({ hasMain, project }) => (hasMain ? [project.qualifier] : []));
  function unused({ production, wired, applications }: Usages): string[] {
    const running = modulesRunByApplications(projects, resolve, [
      ...new Set([...applications, ...entries]),
    ]);
    return candidates
      .filter(({ source }) => running.has(source.project.qualifier))
      .map(keyOf)
      .filter((key) => !(tested.has(key) || production.has(key) || wired.has(key)));
  }
  const keys = new Set(unusedKeys(projects, resolve, unused).keys);
  return candidates.filter((candidate) => keys.has(keyOf(candidate)));
}

function judged(build: WholeBuild): Declaration[] {
  const unused = unusedDeclarations(build);
  if (unused.length === 0 || findsEveryClass(build.texts())) {
    return [];
  }
  const scanned = scannedSubtypes(build.texts());
  const isFound = foundWithoutName(build.texts(), build.declarations());
  return unnamed(
    unused.filter((declaration) => !(scanned.has(declaration.simpleName) || isFound(declaration))),
    { projectRoot: build.projectRoot, texts: build.texts() },
  );
}

export function readUnusedClassFindings(build: WholeBuild, options: Checked): Finding[] {
  return wholeBuildFindings(build, options, (read) => judged(read).map(finding));
}
