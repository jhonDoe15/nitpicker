import { isUtf8 } from 'node:buffer';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { isSureOwnRule } from './own/own-rule.mts';
import { isQuiet } from './quiet/quiet-ruleset.mts';
import { propertyTable } from './property-table.mts';
import { isSurePattern } from './property-values.mts';
import { strictXml, type StrictElement } from './strict-xml.mts';
import { isSureCategory, isSureReference, type Kinds } from './sure-rules.mts';

type Shipped = {
  readonly rulesets: ReadonlySet<string>;
  readonly rules: ReadonlyMap<string, Kinds>;
};

const PLAIN_PATH = /^(?:[A-Za-z]:)?[\w ./\\@+~-]+\.xml$/u;
const PMD_JARS = ['pmd-core', 'pmd-java'];
const QUICK_START = 'rulesets/java/quickstart.xml';
const PLACEHOLDER = '{';
const EVERY_RULE: readonly (readonly [string, string])[] = [
  ['violationSuppressXPath', 'any'],
  ['violationSuppressRegex', 'pattern'],
];

function shippedOf({ rules }: ReturnType<typeof propertyTable>): Shipped {
  const kinds = Object.entries(rules).map(([name, { category, properties }]) => ({
    ruleset: `category/java/${category}.xml`,
    name,
    kinds: new Map([...EVERY_RULE, ...Object.entries(properties)]),
  }));
  return {
    rulesets: new Set([QUICK_START, ...kinds.map(({ ruleset }) => ruleset)]),
    rules: new Map(kinds.map((rule) => [`${rule.ruleset}/${rule.name}`, rule.kinds])),
  };
}

function isSureRule(rule: StrictElement, { rulesets, rules }: Shipped): boolean {
  const reference = rule.attrs.get('ref');
  if (reference === undefined) {
    return isSureOwnRule(rule, new Map(EVERY_RULE));
  }
  const kinds = rules.get(reference);
  return kinds === undefined
    ? rulesets.has(reference) && isSureCategory(rule)
    : isSureReference(rule, path.posix.basename(reference), kinds);
}

function isSureChild(child: StrictElement, shipped: Shipped): boolean {
  switch (child.name) {
    case 'rule':
      return isSureRule(child, shipped);
    case 'description':
      return true;
    case 'include-pattern':
    case 'exclude-pattern':
      return child.children.length === 0 && isSurePattern(child.text);
    default:
      return false;
  }
}

function isSureFile(file: string, shipped: Shipped): boolean {
  const bytes = readFileSync(file);
  const text = bytes.toString('utf8');
  const root = PLAIN_PATH.test(file) && isUtf8(bytes) ? strictXml(text) : undefined;
  return (
    root?.name === 'ruleset' &&
    root.children.every((child) => isSureChild(child, shipped)) &&
    (!text.includes(PLACEHOLDER) || isQuiet(root, new Set(shipped.rules.keys())))
  );
}

/**
 * Whether PMD loads the rulesets without a doubt, so it need not be asked. False says nothing about
 * them: a rule the project codes, a query, a pattern or a value beyond the few forms known here, a
 * reference to another file, or another PMD.
 */
export function surelyLoads(classpath: readonly string[], rulesets: readonly string[]): boolean {
  const table = propertyTable();
  const names = new Set(classpath.map((jar) => path.basename(jar)));
  const shipped = shippedOf(table);
  return (
    PMD_JARS.every((jar) => names.has(`${jar}-${table.version}.jar`)) &&
    rulesets.every((ruleset) => isSureFile(ruleset, shipped))
  );
}
