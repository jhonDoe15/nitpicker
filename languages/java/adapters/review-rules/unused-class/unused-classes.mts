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
import { deadGroups } from './groups/class-groups.mts';
import { unnamedGroups } from './named-anywhere.mts';
import { nestedCandidates, unnamedNested, type Nested } from './nested/nested-types.mts';

type Reason = { readonly why: string; readonly todo: string };
type Judgement = { readonly reason: Reason; readonly classification: string };
type Users = Usages['users'];
type Judged = {
  readonly groups: readonly (readonly string[])[];
  readonly users: Users;
  readonly judged: ReadonlySet<string>;
};
type Finding = JavaFinding & { readonly location: { readonly line: number } };

const RULE = `${COUPLING}/${UNUSED_CLASS_RULE}`;
const LISTED = 4;
const UNNAMED: Reason = {
  why: 'no code, test or project file names it',
  todo: allowedForm('Delete it.'),
};
const MESSAGE = `Class {name} is not used: {why}. {todo} Code outside this build is not seen. ${EXCEPTION_HINT}`;
const REGISTERED_BY_NAME =
  /^java\.(?!beans\.|net\.(?:URLStreamHandler|ContentHandler)|.*(?:ResourceBundle|Provider|Spi)$)|\.\w*Servlet$/u;

function listed(names: readonly string[]): string {
  const shown = names.length > LISTED ? names.slice(0, LISTED - 1) : names;
  const rest = names.length - shown.length;
  const parts = rest === 0 ? shown : [...shown, `${String(rest)} more`];
  return [parts.slice(0, -1).join(', '), ...parts.slice(-1)].filter(Boolean).join(' and ');
}

function usedOnlyBy(member: Declaration, group: readonly Declaration[], users: Users): Reason {
  const others = group.filter((other) => other !== member).map(({ className }) => className);
  const [only] = others;
  if (only === undefined) {
    return UNNAMED;
  }
  const using = users.get(keyOf(member)) ?? new Set();
  const direct = group.filter((other) => using.has(keyOf(other))).map(({ className }) => className);
  return {
    why:
      others.length === 1
        ? `only ${only} uses it, and nothing uses ${only} otherwise`
        : `only ${listed(direct)} ${direct.length === 1 ? 'uses' : 'use'} it, and nothing outside this group uses ${listed(others)}`,
    todo: allowedForm('Delete these classes together.'),
  };
}

function finding(
  { className, source: { file }, type: { line } }: Declaration,
  { reason, classification }: Judgement,
): Finding {
  return {
    tool: COUPLING,
    rule: UNUSED_CLASS_RULE,
    path: file,
    identity: `class:${className}`,
    symbol: className,
    location: { line },
    ...messageFields(MESSAGE, { name: className, ...reason, exception: exceptionText(RULE, file) }),
    classification,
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

function isRegisteredByName(supertype: string): boolean {
  return REGISTERED_BY_NAME.test(supertype);
}

function removable(build: WholeBuild): Declaration[] {
  const shaped = libraryShaped(build.declarations(), isRegisteredByName);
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

function judgedKeys(build: WholeBuild, candidates: readonly Declaration[]): Judged {
  const { projects } = build;
  const resolve = resolver(ownersOf(projects));
  const tested = testUsages(projects, resolve);
  const entries = build
    .sources()
    .flatMap(({ hasMain, project }) => (hasMain ? [project.qualifier] : []));
  function withoutFramework({ wired, applications }: Usages): string[] {
    const running = modulesRunByApplications(projects, resolve, [
      ...new Set([...applications, ...entries]),
    ]);
    return candidates
      .filter(({ source }) => running.has(source.project.qualifier))
      .map(keyOf)
      .filter((key) => !wired.has(key));
  }
  function groupsOf(usages: Usages): string[][] {
    const { users } = usages;
    return deadGroups(
      withoutFramework(usages).filter((key) => !tested.has(key)),
      users,
    );
  }
  const { usages } = unusedKeys(projects, resolve, withoutFramework);
  return {
    groups: groupsOf(usages),
    users: usages.users,
    judged: new Set(withoutFramework(usages)),
  };
}

function unusedNested(
  build: WholeBuild,
  outers: readonly Declaration[],
  isFound: (declaration: Declaration) => boolean,
): Nested[] {
  const candidates = nestedCandidates(build, outers);
  if (candidates.length === 0) {
    return [];
  }
  const shaped = libraryShaped([...build.declarations(), ...candidates], isRegisteredByName);
  return unnamedNested(
    candidates.filter(
      (nested) => !(shaped.has(nested.className) || isFound(nested) || isFound(nested.outer)),
    ),
    build,
  );
}

function judged(build: WholeBuild): Finding[] {
  const candidates = removable(build);
  const { groups, users, judged: keys } = judgedKeys(build, candidates);
  const byKey = new Map(candidates.map((candidate) => [keyOf(candidate), candidate]));
  const dead = groups.map((group) =>
    group.map((key) => byKey.get(key)).filter((member) => member !== undefined),
  );
  const outers = candidates.filter((candidate) => {
    const key = keyOf(candidate);
    return keys.has(key) && !groups.some((group) => group.includes(key));
  });
  if ((dead.length === 0 && outers.length === 0) || findsEveryClass(build.texts())) {
    return [];
  }
  const scanned = scannedSubtypes(build.texts());
  const byText = foundWithoutName(build.texts(), build.declarations());
  function isFound(declaration: Declaration): boolean {
    return scanned.has(declaration.simpleName) || byText(declaration);
  }
  const unused = unnamedGroups(
    dead.filter((group) => !group.some(isFound)),
    build,
  );
  return [
    ...unused.flatMap((group) =>
      group.map((member) =>
        finding(member, {
          reason: usedOnlyBy(member, group, users),
          classification: group.length === 1 ? 'enforceable' : 'descriptive',
        }),
      ),
    ),
    ...unusedNested(build, outers, isFound).map((nested) =>
      finding(nested, { reason: UNNAMED, classification: 'descriptive' }),
    ),
  ];
}

export function readUnusedClassFindings(build: WholeBuild, options: Checked): Finding[] {
  return wholeBuildFindings(build, options, judged);
}
