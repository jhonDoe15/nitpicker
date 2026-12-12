import { UNUSED_OPTION_RULE } from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import type { KotlinFile, ParameterFact } from '../../typed/kotlin-fact-types.mts';
import type { FactsModule, FactsView } from '../../typed/review-context-types.mts';
import type { FindingFactory, ReviewFinding } from '../../typed/review-finding-types.mts';
import type { CallFact } from './unused-option-types.mts';
import type { CallerNote, OptionUnit, SiteCall } from './unused-option-sites.mts';
import {
  MESSAGES,
  messageFields as untypedMessageFields,
} from '../../../../../../../shared/policy.mts';
import { exceptionText as untypedExceptionText } from '../../../../../../../shared/rules/exceptions.mts';
import { UNUSED_OPTION_SCOPES } from '../../../../../../../shared/unused-api/unused-api-policy.mts';
import { grouping } from '../../kotlin-facts.mts';
import { declaredNames } from '../../spring/spring-names.mts';
import { callReaches, typeAliasNames } from './call-reach.mts';
import { callerNote, hiddenCallers, hiddenInternalCallers } from './unused-option-gaps.mts';
import { limitedUnits, publicFunctionUnits } from './unused-option-units.mts';

const messageFields: (
  template: unknown,
  values: { name: string; scope: string; exception: string },
) => { message: string; allowedForm?: string } = untypedMessageFields;
const exceptionText: (rule: string, path: string) => string = untypedExceptionText;
const declaredOf: (files: KotlinFile[]) => Set<string> = declaredNames;

type CallIndex = Map<string, SiteCall[]>;
type JudgeOptions = {
  calls: (name: string) => SiteCall[];
  references: Set<string>;
  mentionedInJava: (name: string) => boolean;
  finding: FindingFactory;
  scope: string;
};
type UnusedOptionOptions = {
  finding: FindingFactory;
  reportRoot: string;
  build?: FactsView | undefined;
  mentionedInJava: (name: string) => boolean;
  serialization: boolean;
};

export const UNUSED_OPTION_TOOL = 'structure';

const SCOPES = UNUSED_OPTION_SCOPES.kotlin;
const NOTE_SYMBOL = 'callers-not-analyzed';
const LISTED_GAPS = 5;
const NULLABLE = /\?$/u;
const COPY = 'copy';

function typeAliases(files: KotlinFile[]): Map<string, string | undefined> {
  return new Map(
    files.flatMap(({ typeAliases: declared = [] }) =>
      declared.map(({ name, target }): [string, string | undefined] => [
        name,
        target.replace(NULLABLE, '').split('.').at(-1),
      ]),
    ),
  );
}

function callsByName(
  files: KotlinFile[],
  { aliases: aliasOption, declared = files }: { aliases?: false; declared?: KotlinFile[] } = {},
): CallIndex {
  const { groups: calls, append } = grouping<string, SiteCall>();
  const targets =
    aliasOption !== false ? typeAliases(files) : new Map<string, string | undefined>();
  const named = typeAliasNames(declared);
  for (const file of files) {
    const aliases = new Map(
      file.imports
        .filter(({ alias }) => alias !== undefined)
        .map(({ alias, path }): [string | undefined, string | undefined] => [
          alias,
          path.split('.').at(-1),
        ]),
    );
    for (const call of file.calls) {
      const name = aliases.get(call.name) ?? targets.get(call.name) ?? call.name;
      append(name, {
        ...call,
        origin: file,
        aliased: name !== call.name,
        typeAliases: named,
      });
    }
  }
  return calls;
}

function referencedNames(files: KotlinFile[]): Set<string> {
  return new Set(files.flatMap((file) => file.references));
}

function isCompatible(call: CallFact, unit: OptionUnit): boolean {
  const names = new Set(unit.parameters.map(({ name }) => name));
  return (
    call.positional + call.named.length + (call.lambda ? 1 : 0) <= unit.parameters.length &&
    call.named.every((name) => names.has(name))
  );
}

function fills(
  call: CallFact,
  { parameter, index, last }: { parameter: ParameterFact; index: number; last: number },
): boolean {
  return (
    call.spread ||
    call.named.includes(parameter.name) ||
    call.positional > index ||
    (call.lambda && index === last)
  );
}

function unusedParameters(
  unit: OptionUnit,
  calls: SiteCall[],
  copies: SiteCall[],
): ParameterFact[] {
  const constructed = calls.filter(
    (call) => isCompatible(call, unit) && callReaches(call, unit.declaration),
  );
  if (constructed.length === 0) {
    return [];
  }
  const compatible = [
    ...constructed,
    ...(unit.data ? copies.filter((call) => isCompatible(call, unit)) : []),
  ];
  return unit.parameters
    .map((parameter, index) => ({ parameter, index, last: unit.parameters.length - 1 }))
    .filter(
      (slot) =>
        slot.parameter.default &&
        !slot.parameter.vararg &&
        !compatible.some((call) => fills(call, slot)),
    )
    .map(({ parameter }) => parameter);
}

function optionFinding(
  { finding, scope }: { finding: FindingFactory; scope: string },
  unit: OptionUnit,
  parameter: ParameterFact,
): ReviewFinding {
  const symbol = `${unit.label}.${parameter.name}`;
  return finding({
    tool: UNUSED_OPTION_TOOL,
    rule: UNUSED_OPTION_RULE,
    file: unit.file,
    line: parameter.line,
    symbol,
    ...messageFields(MESSAGES.unusedOption, {
      name: symbol,
      scope,
      exception: exceptionText(UNUSED_OPTION_RULE, unit.file),
    }),
  });
}

function judge(
  units: OptionUnit[],
  { calls, references, mentionedInJava, finding, scope }: JudgeOptions,
): ReviewFinding[] {
  return units
    .filter((unit) => !references.has(unit.callee))
    .flatMap((unit) => {
      const unused = unusedParameters(unit, calls(unit.callee), calls(COPY));
      if (unused.length === 0 || mentionedInJava(unit.callee)) {
        return [];
      }
      return unused.map((parameter) => optionFinding({ finding, scope }, unit, parameter));
    });
}

function noteFinding(note: CallerNote, finding: FindingFactory): ReviewFinding {
  const listed = note.gaps.slice(0, LISTED_GAPS).join(', ');
  const extra = note.gaps.length - LISTED_GAPS;
  const more = extra > 0 ? ` and ${String(extra)} more` : '';
  const anchor = finding({
    tool: UNUSED_OPTION_TOOL,
    rule: UNUSED_OPTION_RULE,
    file: note.unit.file,
    line: note.unit.line,
    symbol: NOTE_SYMBOL,
    message: '',
  });
  return {
    ...anchor,
    message:
      `${note.kinds} are not checked for unused options where these can call them: the facts ` +
      `do not cover ${listed}${more}.`,
    classification: 'descriptive',
  };
}

function noteFindings({
  build,
  reportRoot,
  finding,
}: {
  build: FactsView;
  reportRoot: string;
  finding: FindingFactory;
}): ReviewFinding[] {
  const note = callerNote(build);
  return note?.reportRoot === reportRoot ? [noteFinding(note, finding)] : [];
}

function publicFindings(
  own: KotlinFile[],
  module: FactsModule,
  { build, finding }: { build: FactsView; finding: FindingFactory },
): ReviewFinding[] {
  if (hiddenCallers(build, module).length > 0) {
    return [];
  }
  const declared = build.memo(
    'unused-option-declared',
    () => declaredOf(build.files),
    (value): value is Set<string> => value instanceof Set,
  );
  const units = own
    .filter(({ test }) => !test)
    .flatMap((file) => publicFunctionUnits(file, declared));
  const production = build.memo(
    'unused-option-calls',
    () =>
      callsByName(
        build.files.filter(({ test }) => !test),
        { aliases: false },
      ),
    (value): value is CallIndex => value instanceof Map,
  );
  const published = module.manifest['published'] === true;
  const tests = published
    ? callsByName(
        own.filter(({ test }) => test),
        { aliases: false, declared: build.files },
      )
    : new Map<string, SiteCall[]>();
  return judge(units, {
    calls: (name) => [...(production.get(name) ?? []), ...(tests.get(name) ?? [])],
    references: build.memo(
      'unused-option-references',
      () => referencedNames(build.files),
      (value): value is Set<string> => value instanceof Set,
    ),
    mentionedInJava: build.mentionedInJava,
    finding,
    scope: published ? SCOPES.published : SCOPES.private,
  });
}

export function unusedOptionFindings(
  files: KotlinFile[],
  options: UnusedOptionOptions,
): ReviewFinding[] {
  const { build, reportRoot, finding, mentionedInJava, serialization } = options;
  const module = build?.modules.find((entry) => entry.reportRoot === reportRoot);
  const internalHidden =
    build !== undefined && module !== undefined && hiddenInternalCallers(build, module).length > 0;
  const calls = callsByName(files);
  const limited = judge(
    files
      .filter(({ test }) => !test)
      .flatMap((file) => limitedUnits(file, serialization))
      .filter((unit) => !(internalHidden && unit.internal)),
    {
      calls: (name) => calls.get(name) ?? [],
      references: referencedNames(files),
      mentionedInJava,
      finding,
      scope: SCOPES.local,
    },
  );
  return build === undefined || module === undefined
    ? limited
    : [
        ...limited,
        ...publicFindings(files, module, { build, finding }),
        ...noteFindings({ build, reportRoot, finding }),
      ];
}
