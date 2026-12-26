import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';

function attributeNamed(
  opening: TSESTree.JSXOpeningElement,
  name: string,
): TSESTree.JSXAttribute | undefined {
  return opening.attributes.find(
    (attribute): attribute is TSESTree.JSXAttribute =>
      attribute.type === AST_NODE_TYPES.JSXAttribute &&
      attribute.name.type === AST_NODE_TYPES.JSXIdentifier &&
      attribute.name.name === name,
  );
}

export function inKeyAttribute(node: TSESTree.Node): boolean {
  const owner = ancestorsOf(node).find(
    (ancestor): ancestor is TSESTree.JSXAttribute => ancestor.type === AST_NODE_TYPES.JSXAttribute,
  );
  return owner !== undefined && attributeNamed(owner.parent, 'key') === owner;
}
