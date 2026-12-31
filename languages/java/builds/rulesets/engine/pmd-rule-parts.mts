import { childrenNamed, type XmlElement } from '../../../../../shared/ingest/report-records.mts';
import type { ResolvedRule } from './pmd-catalog.mts';
import { PORTED_RULES, UNUSED_SUPPRESSION_RULE } from './ported/pmd-ported-rules.mts';
import { TUNED_RULES } from './ported/pmd-tuned-rules.mts';

export type EngineRule = {
  readonly name: string;
  readonly xpath: string;
  readonly port: string;
  readonly message: string;
  readonly suppress: string;
  readonly properties: Readonly<Record<string, { readonly type: string; readonly value: string }>>;
  readonly include: readonly string[];
  readonly exclude: readonly string[];
  readonly vouch: boolean;
};
type RuleProperty = { readonly type: string; readonly value: string };

/**
 * Engine rules about main code that PMD has no counterpart of. They read only the main files of a
 * module, some of them all before they report, and their rows print as PMD rows.
 */
export const MAIN_SOURCE_RULES = [
  'ThreadLocalNeverRemoved',
  'BypassedCollaborator',
  'HttpClientWithoutBootBuilder',
  'SelfBuiltClient',
  'HandBuiltBean',
  'SpringSecurityShadowedMatcher',
  'ConfigurationPropertiesNotValidated',
  'NestedConstraintsNotCascaded',
  'ValidationProviderMissing',
  'ServiceConstraintsNotValidated',
];

const XPATH_RULE = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
const QUERY = 'xpath';
const SUPPRESS_QUERY = 'violationSuppressXPath';
const SUPPRESS_REGEX = 'violationSuppressRegex';
const QUERY_PROPERTIES: readonly string[] = [QUERY, SUPPRESS_QUERY, SUPPRESS_REGEX];
const PARITY_TESTED_TYPES: ReadonlySet<string> = new Set([
  'String',
  'Regex',
  'Boolean',
  'Integer',
  'List[String]',
]);
const SHIPPED_CATEGORY = 'category/';
const PMD_DEFAULT_JAVA_VERSION = 25;
const PREVIEW_RANK = 0.5;
const ERROR_PRIORITIES = new Set(['1', '2']);
const WARNING_PRIORITY = '3';
const DEFAULT_PRIORITY = '5';
const QUOTED_SECTION = /\\Q(?<literal>[\s\S]*?)(?:\\E|$)/gu;
const REGEX_SPECIAL = /[$()*+.?[\\\]^{|}]/gu;

function propertyElements(element: XmlElement): XmlElement[] {
  return childrenNamed(element, 'properties').flatMap((group) => {
    const named = childrenNamed(group, 'property');
    const names = named.map(({ attrs }) => attrs['name']);
    return named.filter(({ attrs }, at) => names.indexOf(attrs['name']) === at);
  });
}

function valueOf(property: XmlElement): string {
  return childrenNamed(property, 'value')[0]?.text ?? property.attrs['value'] ?? '';
}

function ruleProperties({ definition, overrides }: ResolvedRule): Map<string, RuleProperty> {
  const properties = new Map<string, RuleProperty>();
  for (const property of [definition, ...overrides].flatMap(propertyElements)) {
    const name = property.attrs['name'] ?? '';
    const type = properties.get(name)?.type || (property.attrs['type'] ?? '');
    properties.set(name, { type, value: valueOf(property) });
  }
  return properties;
}

export function overriddenProperties({ overrides }: ResolvedRule): XmlElement[] {
  const properties = new Map<string, XmlElement>();
  for (const property of overrides.flatMap(propertyElements)) {
    properties.set(property.attrs['name'] ?? '', property);
  }
  return [...properties.values()];
}

function lastOf<Value>(values: readonly (Value | undefined)[]): Value | undefined {
  return values.findLast((value) => value !== undefined);
}

export function overriddenMessage({ overrides }: ResolvedRule): string | undefined {
  return lastOf(overrides.map(({ attrs }) => attrs['message']));
}

export function overriddenPriority({ overrides }: ResolvedRule): string | undefined {
  return lastOf(overrides.map((element) => childrenNamed(element, 'priority')[0]?.text?.trim()));
}

function ruleMessage(rule: ResolvedRule): string {
  return overriddenMessage(rule) ?? rule.definition.attrs['message'] ?? '';
}

export function ruleLevel(rule: ResolvedRule): 'error' | 'warning' | 'note' {
  const priority =
    overriddenPriority(rule) ??
    childrenNamed(rule.definition, 'priority')[0]?.text?.trim() ??
    DEFAULT_PRIORITY;
  if (ERROR_PRIORITIES.has(priority)) {
    return 'error';
  }
  return priority === WARNING_PRIORITY ? 'warning' : 'note';
}

function portOf(rule: ResolvedRule): string {
  const name = rule.definition.attrs['class'];
  return name !== undefined && PORTED_RULES.has(name) ? name : '';
}

export function needsWholeRun(rule: ResolvedRule): boolean {
  return rule.definition.attrs['class'] === UNUSED_SUPPRESSION_RULE;
}

function versionRank(version: string): number {
  const [number = '', preview] = version.split('-');
  const major = number.startsWith('1.') ? number.slice(2) : number;
  return Number(major) + (preview === undefined ? 0 : PREVIEW_RANK);
}

/**
 * Whether the rule's language version bounds include the Java version the pinned PMD 7.16.0 parses at
 * without `--use-version`; PMD skips any other rule without a word. `1.x` ranks as `x` and `N-preview`
 * ranks above `N`.
 */
export function appliesAtPmdVersion({ definition }: ResolvedRule): boolean {
  const { minimumLanguageVersion: min, maximumLanguageVersion: max } = definition.attrs;
  return (
    (min === undefined || versionRank(min) <= PMD_DEFAULT_JAVA_VERSION) &&
    (max === undefined || versionRank(max) >= PMD_DEFAULT_JAVA_VERSION)
  );
}

export function runsOnPmd(rule: ResolvedRule): boolean {
  return !runsOnEngine(rule) && appliesAtPmdVersion(rule);
}

function isWrittenQuery(
  rule: ResolvedRule,
  properties: ReturnType<typeof ruleProperties>,
): boolean {
  const xpath = properties.get(QUERY)?.value;
  return (
    rule.definition.attrs['class'] === XPATH_RULE && xpath !== undefined && xpath.trim() !== ''
  );
}

export function runsOnEngine(rule: ResolvedRule): boolean {
  const { attrs } = rule.definition;
  const properties = ruleProperties(rule);
  return (
    (isWrittenQuery(rule, properties) || portOf(rule) !== '') &&
    attrs['language'] === 'java' &&
    appliesAtPmdVersion(rule) &&
    (properties.get(SUPPRESS_REGEX)?.value ?? '') === ''
  );
}

function queryRuleOnPmd(rule: ResolvedRule): string | undefined {
  if (ruleMessage(rule).includes(`\${`)) {
    return `its message uses \${...}`;
  }
  const odd = [...ruleProperties(rule)].find(
    ([name, { type }]) => !(QUERY_PROPERTIES.includes(name) || PARITY_TESTED_TYPES.has(type)),
  );
  return odd === undefined
    ? undefined
    : `its property ${odd[0]} has no type the engine is tested on`;
}

function portRuleOnPmd(rule: ResolvedRule): string | undefined {
  if (!rule.source.startsWith(SHIPPED_CATEGORY)) {
    return 'its class does not come from a shipped category';
  }
  if (overriddenMessage(rule) !== undefined) {
    return 'an override changes its message';
  }
  const changed = overriddenProperties(rule).some(({ attrs }) => attrs['name'] !== SUPPRESS_QUERY);
  return changed && !TUNED_RULES.has(portOf(rule))
    ? 'an override changes its properties'
    : undefined;
}

/**
 * Why a rule of the project's own rulesets stays on PMD, or undefined when the engine may answer it.
 * What the parity cases do not cover is kept back, so the engine's rows equal PMD's by construction.
 */
export function projectRuleOnPmd(rule: ResolvedRule): string | undefined {
  if (!runsOnEngine(rule)) {
    return 'the engine does not run it';
  }
  return portOf(rule) === '' ? queryRuleOnPmd(rule) : portRuleOnPmd(rule);
}

export function portablePattern(javaPattern: string): string {
  return javaPattern.replaceAll(QUOTED_SECTION, (_: string, literal: string) =>
    literal.replaceAll(REGEX_SPECIAL, (special) => `\\${special}`),
  );
}

export function engineRule(
  rule: ResolvedRule,
  scope: { readonly include: readonly string[]; readonly exclude: readonly string[] },
  vouched = false,
): EngineRule {
  const properties = ruleProperties(rule);
  return {
    name: rule.name,
    xpath: properties.get(QUERY)?.value ?? '',
    port: portOf(rule),
    message: ruleMessage(rule),
    suppress: properties.get(SUPPRESS_QUERY)?.value ?? '',
    properties: Object.fromEntries(
      [...properties].filter(([name]) => !QUERY_PROPERTIES.includes(name)),
    ),
    include: scope.include.map(portablePattern),
    exclude: scope.exclude.map(portablePattern),
    vouch: vouched,
  };
}
