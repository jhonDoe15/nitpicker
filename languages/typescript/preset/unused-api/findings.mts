import { readFileSync } from 'node:fs';
import type { Finding } from '../../../../shared/values/findings.mts';
import {
  type MemberSite,
  type RegistryData,
  type TargetData,
  registryData,
} from './engine/registry-data.mts';
import type { FileInfo, Reference, Registry } from './typed/context-types.mts';
import { MESSAGES, messageFields } from '../../../../shared/policy.mts';
import {
  UNUSED_API_RULE_IDS,
  UNUSED_OPTION_SCOPES,
} from '../../../../shared/unused-api/unused-api-policy.mts';
import { exceptionText } from '../../../../shared/rules/exceptions.mts';
import { occurrenceCounter } from '../../../../shared/rules/finding-parts.mts';
import { platformVariants, unreadMembers, type Variants } from './unread/unread-props.mts';

type IsExcepted = (rule: string, ...candidates: readonly unknown[]) => boolean;
type FindingContext = {
  readonly owned: ReadonlyMap<string, FileInfo>;
  readonly analyzerName: string;
  readonly isExcepted: IsExcepted;
};
type State = FindingContext & {
  readonly variants: Variants;
  readonly cloned: readonly Reference[];
  readonly nextOccurrence: (key: string) => number;
};

type Rule = {
  readonly rule: string;
  readonly message: unknown;
  readonly classification: Finding['classification'];
};

const UNPASSED: Readonly<Record<TargetData['kind'], Rule>> = {
  component: {
    rule: UNUSED_API_RULE_IDS.unusedProp,
    message: MESSAGES.unusedProp,
    classification: 'enforceable',
  },
  function: {
    rule: UNUSED_API_RULE_IDS.unusedOption,
    message: MESSAGES.unusedOption,
    classification: 'enforceable',
  },
};
const UNREAD: Rule = {
  rule: UNUSED_API_RULE_IDS.unusedProp,
  message: MESSAGES.unreadProp,
  classification: 'descriptive',
};

function countsFor(target: TargetData): (reference: Reference) => boolean {
  const published = target.package?.published === true;
  const packageDir = target.package?.dir;
  return (reference) =>
    reference.role === 'production' || (published && reference.packageDir === packageDir);
}

function passedNames(target: TargetData, cloned: readonly Reference[]): Set<string> | undefined {
  const counts = countsFor(target);
  const references = target.refs.filter(counts);
  const calls = references.filter(({ kind }) => kind === 'call');
  const passing = [
    ...references.filter(({ kind }) => kind !== 'escape'),
    ...(target.kind === 'component' ? cloned.filter(counts) : []),
  ];
  const isJudgeable =
    calls.length > 0 &&
    references.every(({ kind }) => kind !== 'escape') &&
    passing.every(({ passes }) => passes?.all !== true);
  return isJudgeable
    ? new Set(passing.flatMap(({ passes }) => [...(passes?.names ?? [])]))
    : undefined;
}

function memberFinding({
  target,
  member,
  context,
  as: { rule, message, classification },
}: {
  readonly target: TargetData;
  readonly member: MemberSite;
  readonly context: State;
  readonly as: Rule;
}): Finding {
  const file = context.owned.get(member.fileName);
  if (file === undefined) {
    throw new TypeError(`Unowned declaration of ${target.name}.${member.name}`);
  }
  const symbol = `${target.name}.${member.name}`;
  const occurrence = context.nextOccurrence(`${rule}\0${file.path}\0${symbol}`);
  const scopes = UNUSED_OPTION_SCOPES.typescript;
  const scope = target.package?.published ? scopes.published : scopes.private;
  return {
    tool: context.analyzerName,
    rule,
    path: file.path,
    identity: occurrence === 1 ? symbol : `${symbol}#${String(occurrence)}`,
    ...messageFields(message, {
      name: symbol,
      component: target.name,
      prop: member.name,
      scope,
      exception: exceptionText(rule, file.path),
    }),
    classification,
    symbol,
    location: { line: member.line },
  };
}

function targetFindings(target: TargetData, context: State): Finding[] {
  const passed = passedNames(target, context.cloned);
  const unpassed =
    passed === undefined ? [] : target.members.filter(({ name }) => !passed.has(name));
  const references = target.refs.filter(countsFor(target));
  const unread = unreadMembers(target, { references, variants: context.variants });
  return [
    ...unpassed.map((member) => ({ member, as: UNPASSED[target.kind] })),
    ...unread.map((member) => ({ member, as: UNREAD })),
  ]
    .map((found) => memberFinding({ target, context, ...found }))
    .filter((finding) => !context.isExcepted(finding.rule, finding.path));
}

export function registryDataFindings(registry: RegistryData, context: FindingContext): Finding[] {
  const state = {
    ...context,
    cloned: registry.cloned,
    variants: platformVariants(context.owned, (fileName) => readFileSync(fileName, 'utf8')),
    nextOccurrence: occurrenceCounter(),
  };
  return registry.targets
    .flatMap((target) => targetFindings(target, state))
    .toSorted(
      (left, right) =>
        left.path.localeCompare(right.path) || left.identity.localeCompare(right.identity),
    );
}

export function unusedApiFindings(registry: Registry, context: FindingContext): Finding[] {
  return registryDataFindings(registryData(registry), context);
}
