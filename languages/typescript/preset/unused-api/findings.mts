import type TypeScript from 'typescript';
import type { Finding } from '../../../../shared/values/findings.mts';
import type { FileInfo, Reference, Registry, Target } from './typed/context-types.mts';
import { MESSAGES, messageFields } from '../../../../shared/policy.mts';
import {
  UNUSED_API_RULE_IDS,
  UNUSED_OPTION_SCOPES,
} from '../../../../shared/unused-api/unused-api-policy.mts';
import { exceptionText } from '../../../../shared/rules/exceptions.mts';
import { occurrenceCounter } from '../../../../shared/rules/finding-parts.mts';

type IsExcepted = (rule: string, ...candidates: readonly unknown[]) => boolean;
type FindingContext = {
  readonly owned: ReadonlyMap<string, FileInfo>;
  readonly analyzerName: string;
  readonly isExcepted: IsExcepted;
};
type State = FindingContext & {
  readonly cloned: readonly Reference[];
  readonly nextOccurrence: (key: string) => number;
};

type Rule = { readonly rule: string; readonly message: unknown };

type Member = readonly [string, TypeScript.Declaration];

const UNPASSED: Readonly<Record<Target['kind'], Rule>> = {
  component: {
    rule: UNUSED_API_RULE_IDS.unusedProp,
    message: MESSAGES.unusedProp,
  },
  function: {
    rule: UNUSED_API_RULE_IDS.unusedOption,
    message: MESSAGES.unusedOption,
  },
};
function countsFor(target: Target): (reference: Reference) => boolean {
  const published = target.package?.published === true;
  const packageDir = target.package?.dir;
  return (reference) =>
    reference.role === 'production' || (published && reference.packageDir === packageDir);
}

function passedNames(target: Target, cloned: readonly Reference[]): Set<string> | undefined {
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

function declarationLine(declaration: TypeScript.Declaration, file: TypeScript.SourceFile): number {
  return file.getLineAndCharacterOfPosition(declaration.getStart(file)).line + 1;
}

function memberFinding(target: Target, [name, declaration]: Member, context: State): Finding {
  const declaring = declaration.getSourceFile();
  const file = context.owned.get(declaring.fileName);
  const symbol = `${target.name}.${name}`;
  if (file === undefined) {
    throw new TypeError(`Unowned declaration of ${symbol}`);
  }
  const { rule, message } = UNPASSED[target.kind];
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
      prop: name,
      scope,
      exception: exceptionText(rule, file.path),
    }),
    classification: 'enforceable',
    symbol,
    location: { line: declarationLine(declaration, declaring) },
  };
}

function targetFindings(target: Target, context: State): Finding[] {
  const passed = passedNames(target, context.cloned);
  return passed === undefined
    ? []
    : [...target.members]
        .filter(([name]) => !passed.has(name))
        .map((member) => memberFinding(target, member, context))
        .filter((finding) => !context.isExcepted(finding.rule, finding.path));
}

/** The props and options no caller passes, as the fixers take them out. The structure check asks the engine. */
export function unusedApiFindings(registry: Registry, context: FindingContext): Finding[] {
  const state = { ...context, cloned: registry.cloned, nextOccurrence: occurrenceCounter() };
  return registry.targets
    .flatMap((target) => targetFindings(target, state))
    .toSorted(
      (left, right) =>
        left.path.localeCompare(right.path) || left.identity.localeCompare(right.identity),
    );
}
