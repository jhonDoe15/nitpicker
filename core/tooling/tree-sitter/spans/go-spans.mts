import type { Node } from 'web-tree-sitter';
import { fieldText, spanOf, textOf, type TreeSpan } from './node-spans.mts';

function receiverOf(method: Node): string {
  return textOf(method.descendantsOfType('type_identifier').slice(0, 1));
}

function literalSpans(specification: Node): TreeSpan[] {
  const names = specification.childrenForFieldName('name');
  return specification
    .childrenForFieldName('value')
    .flatMap(({ namedChildren }) => namedChildren)
    .flatMap((value, index) =>
      value.descendantsOfType('func_literal').length === 0
        ? []
        : [spanOf(value, textOf(names.slice(index, index + 1)))],
    );
}

export function goSpans(root: Node): TreeSpan[] {
  return root.namedChildren.flatMap((node) => {
    switch (node.type) {
      case 'function_declaration': {
        return [spanOf(node, fieldText(node, 'name'))];
      }
      case 'method_declaration': {
        return [spanOf(node, `${receiverOf(node)}.${fieldText(node, 'name')}`)];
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
