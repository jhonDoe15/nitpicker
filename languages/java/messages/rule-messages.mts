import { textOf } from '../../../shared/values/readers.mts';
import { SOURCE_RULE_IDS } from '../catalog/kotlin/rules/kotlin-rule-names.mts';
import { checkstyleRuleName } from '../catalog/checkstyle-names.mts';
import { readFileSync } from 'node:fs';
import { hasExceptionRoute } from '../../../shared/messages/exception-sentence.mts';
import { definedField } from '../../../shared/messages/messages.mts';
import { exceptionHint } from '../../../shared/rules/exceptions.mts';
import { JAVA_FORMATTER_TOOLS, NOT_YOUR_JAVA_FORMATTER } from '../adapters/style/java-style.mts';
import { lazy } from '../../../shared/rules/finding-parts.mts';

export type CatalogEntry = {
  readonly mayBeIntended: boolean;
  readonly fix?: string | undefined;
  readonly layout?: true;
};

type RoutedFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly message?: string | undefined;
  readonly classification?: string | undefined;
  readonly [field: string]: unknown;
};

type RuleMessageOptions = {
  preset?: string | undefined;
  javaStyle?: string | undefined;
} & Readonly<Record<string, unknown>>;
type Catalog = Record<string, CatalogEntry>;
type FormRule = (sentence: string) => string | undefined;
const parseCatalog: (text: string) => Catalog = JSON.parse;

export const CATALOG_TOOLS = ['pmd', 'checkstyle', 'spotbugs'];
const catalogs = lazy(
  () => new Map(CATALOG_TOOLS.map((tool): [string, Catalog] => [tool, readCatalog(tool)])),
);
const DETEKT = 'detekt';
const ROUTED = new Set([
  ...CATALOG_TOOLS,
  'javac',
  'forbiddenapis',
  'duplicates',
  'coupling/package-cycle',
  'coupling/test-only-export',
  'detekt',
  'dependencies',
  'spring',
]);
const SENTENCE_END = /[.!?;:]$/u;
const EXCLUDE_ROUTE = /to "exclude" in nitpicker\.config\.json\.$/u;
const FIRST_SENTENCE = /^.*?[.!?](?= |$)/u;
const leadingFormRules = lazy(
  () =>
    new Map<string, FormRule>([
      ...rulesetNames('spring-ruleset.xml').map((name): [string, FormRule] => [
        name,
        (sentence) => sentence,
      ]),
      ...rulesetNames('spring-test-ruleset.xml').map((name): [string, FormRule] => [
        name,
        (sentence) => FIRST_SENTENCE.exec(sentence)?.[0] ?? sentence,
      ]),
    ]),
);

export function readCatalog(tool: string): Catalog {
  return parseCatalog(readFileSync(new URL(`./${tool}.json`, import.meta.url), 'utf8'));
}

function rulesetNames(file: string): string[] {
  const text = readFileSync(new URL(`../gradle/${file}`, import.meta.url), 'utf8');
  return Array.from(text.matchAll(/<rule name="([A-Za-z]+)"/gu), ([, name]) => String(name));
}

function layoutFix(javaStyle: string | undefined): string {
  if (javaStyle === 'none') {
    return 'Fix this layout by hand; no Java formatter runs.';
  }
  if (javaStyle === 'spring') {
    return "Format this file with Spring Java Format, the build's apply goal or format task; nitpicker does not run it.";
  }
  const formatter = JAVA_FORMATTER_TOOLS[javaStyle ?? '']?.label ?? 'your Java formatter';
  return `Run nitpicker --fix or ${formatter} on the file; either fixes this layout. ${NOT_YOUR_JAVA_FORMATTER}`;
}

function catalogEntryOf(tool: string, rule: string): CatalogEntry | undefined {
  const catalog: Catalog = catalogs().get(tool) ?? {};
  return Object.hasOwn(catalog, rule) ? catalog[rule] : undefined;
}

export function withRuleMessage<Found extends RoutedFinding>(
  finding: Found,
  { preset = 'java', javaStyle }: RuleMessageOptions = {},
): Found & { readonly allowedForm?: string } {
  if (!(ROUTED.has(finding.tool) || ROUTED.has(`${finding.tool}/${finding.rule}`))) {
    return finding;
  }
  const rule = finding.tool === 'checkstyle' ? checkstyleRuleName(finding.rule) : finding.rule;
  const entry = catalogEntryOf(finding.tool, rule);
  const lifting =
    finding.classification === 'enforceable' && entry?.mayBeIntended !== false
      ? exceptionRuleFor({ ...finding, rule }, preset)
      : undefined;
  return {
    ...finding,
    rule,
    ...ruleMessage({ ...finding, rule }, entry, { javaStyle, lifting }),
  };
}

export function isLayoutRule(tool: string, rule: string): boolean {
  return catalogEntryOf(tool, rule)?.layout === true;
}

function kotlinExceptionRule(finding: RoutedFinding): string | undefined {
  const qualified = `${finding.tool}/${finding.rule}`;
  if (finding.tool === DETEKT && SOURCE_RULE_IDS.includes(finding.rule)) {
    return finding.rule;
  }
  const javaSource = finding.path.endsWith('.java') && finding.tool !== DETEKT;
  return javaSource || qualified === 'coupling/test-only-export' ? qualified : undefined;
}

function exceptionRuleFor(finding: RoutedFinding, preset: string): string | undefined {
  if (preset === 'kotlin') {
    return kotlinExceptionRule(finding);
  }
  return preset === 'java' && finding.tool !== DETEKT
    ? `${finding.tool}/${finding.rule}`
    : undefined;
}

export function applyRuleMessages<Found extends RoutedFinding>(
  findings: readonly Found[],
  options?: RuleMessageOptions,
): Found[] {
  return findings.map((finding) => withRuleMessage(finding, options));
}

type Route = { javaStyle: string | undefined; lifting: string | undefined };
type Routed = { message: string; allowedForm?: string };

function fixOf(entry: CatalogEntry | undefined, javaStyle: string | undefined): string | undefined {
  return entry?.layout === true ? layoutFix(javaStyle) : entry?.fix;
}

function ruleMessage(
  finding: RoutedFinding,
  entry: CatalogEntry | undefined,
  { javaStyle, lifting }: Route,
): Routed {
  const written = textOf(finding.message);
  const message = written.trim();
  if (hasExceptionRoute(message) || EXCLUDE_ROUTE.test(message)) {
    return { message };
  }
  if (!(catalogs().has(finding.tool) || lifting !== undefined)) {
    return { message: written };
  }
  return composed(finding, message, { fix: fixOf(entry, javaStyle), lifting });
}

function composed(
  finding: RoutedFinding,
  message: string,
  { fix, lifting }: { fix: string | undefined; lifting: string | undefined },
): Routed {
  const sentence = SENTENCE_END.test(message) ? message : `${message}.`;
  return {
    message: [
      sentence,
      ...(typeof fix === 'string' ? [fix] : []),
      ...(lifting === undefined ? [] : [exceptionHint(lifting, finding.path)]),
    ].join(' '),
    ...definedField('allowedForm', typeof fix === 'string' ? fix : leadingForm(finding, sentence)),
  };
}

function leadingForm({ tool, rule }: RoutedFinding, sentence: string): string | undefined {
  return tool === 'pmd' ? leadingFormRules().get(rule)?.(sentence) : undefined;
}
