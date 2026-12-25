import type { Node } from 'web-tree-sitter';
import { childOfType, fieldText, spanOf, textOf, type TreeSpan } from './node-spans.mts';

type Placed = { readonly node: Node; readonly owner: string; readonly type: string };

const TYPES = new Set(['class_declaration', 'object_declaration', 'companion_object']);
const UNPARSED = 'ERROR';
const DESTRUCTURED = 'multi_variable_declaration';
const NAMES = new Set(['identifier', 'variable_declaration', DESTRUCTURED]);
const LISTS = new Set(['source_file', 'class_body', 'enum_class_body', UNPARSED]);
const ACCESSORS = new Map([
  ['getter', 'get'],
  ['setter', 'set'],
]);
const CODE = [
  'lambda_literal',
  'anonymous_function',
  'function_declaration',
  'if_expression',
  'when_expression',
  'try_expression',
];

function plainName(name: string): string {
  return name.replaceAll('`', '');
}

function receiverOf({ namedChildren }: Node): string {
  const name = namedChildren.findIndex(({ type }) => NAMES.has(type));
  return namedChildren
    .slice(0, name)
    .filter(({ type }) => type.endsWith('_type'))
    .map(({ text }) => `${text}.`)
    .join('');
}

function functionSpan(declaration: Node, owner: string): TreeSpan {
  const name = plainName(fieldText(declaration, 'name'));
  return spanOf(declaration, `${owner}${receiverOf(declaration)}${name}`);
}

function propertyNames(property: Node): string {
  return property.namedChildren
    .filter(({ type }) => NAMES.has(type))
    .flatMap((name) => (name.type === DESTRUCTURED ? name.namedChildren : [name]))
    .map((variable) => plainName(textOf(variable.namedChildren.slice(0, 1))))
    .join(', ');
}

function propertySpans(property: Node, owner: string): TreeSpan[] {
  const name = `${owner}${receiverOf(property)}${propertyNames(property)}`;
  const values = property.namedChildren.filter(({ type }) => !ACCESSORS.has(type));
  return values.some((value) => value.descendantsOfType(CODE).length > 0)
    ? [spanOf(property, name)]
    : property.namedChildren.flatMap((accessor) => {
        const verb = ACCESSORS.get(accessor.type);
        return verb === undefined || childOfType(accessor, 'function_body') === undefined
          ? []
          : [spanOf(accessor, `${name}.${verb}`)];
      });
}

function spansIn({ node, owner, type }: Placed): TreeSpan[] {
  if (node.hasError) {
    return [];
  }
  switch (node.type) {
    case 'function_declaration': {
      return [functionSpan(node, owner)];
    }
    case 'secondary_constructor': {
      return [spanOf(node, `${owner}${type}`)];
    }
    case 'anonymous_initializer': {
      return [spanOf(node, `${owner}<init>`)];
    }
    case 'property_declaration': {
      return propertySpans(node, owner);
    }
    default: {
      return [];
    }
  }
}

function membersOf({ node, owner, type }: Placed): Placed[] {
  if (LISTS.has(node.type)) {
    return node.namedChildren.map((member) => ({ node: member, owner, type }));
  }
  const isEntry = node.type === 'enum_entry';
  if (!(isEntry || TYPES.has(node.type))) {
    return [];
  }
  const written = isEntry ? textOf(node.namedChildren.slice(0, 1)) : fieldText(node, 'name');
  const name = plainName(written) || 'Companion';
  return node.namedChildren
    .filter((child) => LISTS.has(child.type))
    .map((body) => ({ node: body, owner: `${owner}${name}.`, type: name }));
}

export function kotlinSpans(root: Node): TreeSpan[] {
  const places: Placed[] = [{ node: root, owner: '', type: '' }];
  for (const place of places) {
    for (const member of membersOf(place)) {
      places.push(member);
    }
  }
  return places.flatMap(spansIn).toSorted((left, right) => left.start - right.start);
}
