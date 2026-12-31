import { isSureValue } from './property-values.mts';
import type { StrictElement } from './strict-xml.mts';

export type Kinds = ReadonlyMap<string, string>;

const PRIORITY_ELEMENT = 'priority';
const VALUE = 'value';
const PRIORITY = /^[1-5]$/u;
const RULE_ATTRIBUTES = new Set(['ref', 'name', 'message', 'externalInfoUrl', 'since', 'language']);
const RULE_CHILDREN = new Set(['description', 'example', PRIORITY_ELEMENT, 'properties']);
const CATEGORY_CHILDREN = new Set(['exclude', PRIORITY_ELEMENT]);
const PROPERTY_ATTRIBUTES = new Set(['name', VALUE, 'description']);

function childrenOf({ children }: StrictElement, name: string): StrictElement[] {
  return children.filter((child) => child.name === name);
}

function hasOnly({ attrs }: StrictElement, allowed: ReadonlySet<string>): boolean {
  return [...attrs.keys()].every((name) => allowed.has(name));
}

function isSurePriority({ text, children }: StrictElement): boolean {
  return children.length === 0 && PRIORITY.test(text);
}

function valueOf({ attrs, children }: StrictElement): string | undefined {
  const [value] = children;
  if (value === undefined) {
    return attrs.get(VALUE);
  }
  const isAlone = children.length === 1 && value.name === VALUE && value.children.length === 0;
  return isAlone && !attrs.has(VALUE) ? value.text : undefined;
}

function isSureProperty(property: StrictElement, kinds: Kinds): boolean {
  const kind = kinds.get(property.attrs.get('name') ?? '');
  const value = valueOf(property);
  return (
    property.name === 'property' &&
    hasOnly(property, PROPERTY_ATTRIBUTES) &&
    kind !== undefined &&
    value !== undefined &&
    isSureValue(kind, value)
  );
}

/** Whether PMD surely takes what a reference to one rule changes about it. */
export function isSureReference(rule: StrictElement, own: string, kinds: Kinds): boolean {
  return (
    hasOnly(rule, RULE_ATTRIBUTES) &&
    (rule.attrs.get('name') ?? own) === own &&
    rule.children.every(({ name }) => RULE_CHILDREN.has(name)) &&
    childrenOf(rule, PRIORITY_ELEMENT).every(isSurePriority) &&
    childrenOf(rule, 'properties').every(({ children }) =>
      children.every((property) => isSureProperty(property, kinds)),
    )
  );
}

/** Whether PMD surely takes what a reference to a whole ruleset changes about its rules. */
export function isSureCategory(rule: StrictElement): boolean {
  return rule.children.every(
    (child) =>
      CATEGORY_CHILDREN.has(child.name) &&
      (child.name === PRIORITY_ELEMENT ? isSurePriority(child) : child.attrs.has('name')),
  );
}
