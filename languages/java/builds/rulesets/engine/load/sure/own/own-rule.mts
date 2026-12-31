import { textOf } from '../../../../../../../../shared/values/readers.mts';
import type { StrictElement } from '../strict-xml.mts';
import {
  childrenOf,
  hasOnly,
  hasSureValue,
  isSurePriority,
  isSureProperty,
  nameOf,
  PRIORITY_ELEMENT,
  RULE_CHILDREN,
  valueOf,
  type Kinds,
} from '../sure-rules.mts';
import { isSureXPath, type Variables } from './sure-xpath.mts';

const XPATH_RULE = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
const QUERY = 'xpath';
const TYPE = 'type';
const RULE_ATTRIBUTES = new Set([
  'name',
  'class',
  'language',
  'message',
  'externalInfoUrl',
  'since',
]);
const DEFINITION_ATTRIBUTES = new Set(['name', TYPE, 'description', 'value']);
const PROPERTY_NAME = /^[A-Za-z]\w*$/u;
const TYPES: ReadonlyMap<string, { readonly kind: string; readonly letter: string }> = new Map([
  ['String', { kind: 'any', letter: 's' }],
  ['Integer', { kind: '0..999999999', letter: '0' }],
  ['Boolean', { kind: 'true|false', letter: 'b' }],
]);

function isDefinition({ attrs }: StrictElement): boolean {
  return attrs.has(TYPE);
}

function typeOf({ attrs }: StrictElement): { kind: string; letter: string } | undefined {
  return TYPES.get(textOf(attrs.get(TYPE)));
}

function isSureDefinition(property: StrictElement, taken: Kinds): boolean {
  const name = nameOf(property);
  return (
    PROPERTY_NAME.test(name) &&
    !taken.has(name) &&
    (property.attrs.get('description') ?? '').trim() !== '' &&
    hasSureValue(property, DEFINITION_ATTRIBUTES, typeOf(property)?.kind)
  );
}

function variablesOf(definitions: readonly StrictElement[]): Variables {
  return new Map(
    definitions.flatMap((property) => {
      const letter = typeOf(property)?.letter;
      return letter === undefined ? [] : [[nameOf(property), letter] as const];
    }),
  );
}

function areSureProperties(properties: readonly StrictElement[], everyRule: Kinds): boolean {
  const kinds = new Map([...everyRule, [QUERY, 'any']]);
  const query = properties.find((property) => nameOf(property) === QUERY);
  const variables = variablesOf(properties.filter(isDefinition));
  return (
    query !== undefined &&
    new Set(properties.map(nameOf)).size === properties.length &&
    isSureXPath(valueOf(query) ?? '', variables) &&
    properties.every((property) =>
      isDefinition(property) ? isSureDefinition(property, kinds) : isSureProperty(property, kinds),
    )
  );
}

/** Whether PMD surely takes a rule that the project writes as an XPath query, given what every rule may set. */
export function isSureOwnRule(rule: StrictElement, everyRule: Kinds): boolean {
  const { attrs, children } = rule;
  const properties = childrenOf(rule, 'properties');
  return (
    hasOnly(rule, RULE_ATTRIBUTES) &&
    PROPERTY_NAME.test(nameOf(rule)) &&
    attrs.get('class') === XPATH_RULE &&
    attrs.get('language') === 'java' &&
    children.every(({ name }) => RULE_CHILDREN.has(name)) &&
    childrenOf(rule, PRIORITY_ELEMENT).every(isSurePriority) &&
    properties.length === 1 &&
    properties.every((element) => areSureProperties(element.children, everyRule))
  );
}
