import type { Node } from 'web-tree-sitter';
import { fieldText, spanOf, type TreeSpan } from './node-spans.mts';

function receiverOf(method: Node): string {
  const [type] = method.childForFieldName('receiver')?.descendantsOfType('type_identifier') ?? [];
  return type === undefined ? '' : `${type.text}.`;
}

function literalSpans(specification: Node): TreeSpan[] {
  const names = specification.childrenForFieldName('name').map(({ text }) => text);
  const values = specification.childForFieldName('value')?.namedChildren ?? [];
  return values.flatMap((value, index) =>
    value.descendantsOfType('func_literal').length === 0
      ? []
      : [spanOf(value, names[index] ?? names.join(', '))],
  );
}

export function goSpans(root: Node): TreeSpan[] {
  return root.namedChildren.flatMap((node) => {
    switch (node.type) {
      case 'function_declaration': {
        return [spanOf(node, fieldText(node, 'name'))];
      }
      case 'method_declaration': {
        return [spanOf(node, `${receiverOf(node)}${fieldText(node, 'name')}`)];
      }
      case 'var_declaration': {
        return node.descendantsOfType('var_spec').flatMap(literalSpans);
      }
      default: {
        return [];
      }
    }
  });
}
