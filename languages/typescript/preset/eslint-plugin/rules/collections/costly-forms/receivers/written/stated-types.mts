import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../../../../../../../shared/traversal.mts';
import { declarationAt, declarationOf } from '../../../../analysis/imported/source-modules.mts';
import { nameOf } from '../../../../typed/node-views.mts';
import { ANY_MEMBER, type Next, type Stated } from './ways.mts';

const SYNTAX_PACKAGES = /^(?:@typescript-eslint\/|@babel\/types$|estree$|typescript$)/u;
const SYNTAX_LISTS: ReadonlySet<string | undefined> = new Set([
  'decorators',
  'elementTypes',
  'parameters',
  'params',
  'typeParameters',
]);
const ABSENT = new Set([AST_NODE_TYPES.TSNullKeyword, AST_NODE_TYPES.TSUndefinedKeyword]);
const LISTS: ReadonlySet<string | undefined> = new Set(['Array', 'ReadonlyArray']);

function rootOf(name: TSESTree.EntityName): TSESTree.EntityName {
  return chainEnd(name, (current) =>
    current.type === AST_NODE_TYPES.TSQualifiedName ? current.left : undefined,
  );
}

function isSyntaxNode({ module }: Stated, name: TSESTree.EntityName): boolean {
  const found = declarationOf(module, rootOf(name), 'type');
  return found !== undefined && 'package' in found && SYNTAX_PACKAGES.test(found.package);
}

function memberTypes({ module, path }: Stated, members: readonly TSESTree.Node[]): Next {
  const [wanted, ...rest] = path;
  const member = members.find(
    (each): each is TSESTree.TSPropertySignature =>
      wanted !== undefined &&
      each.type === AST_NODE_TYPES.TSPropertySignature &&
      nameOf(each.key) === wanted,
  );
  const node = member?.typeAnnotation?.typeAnnotation;
  return node !== undefined && [{ module, node, path: rest }];
}

function declaredType(stated: Stated, name: TSESTree.EntityName): Next {
  const found = declarationAt(stated.module, name, 'type');
  const declared = found?.definition.node;
  if (found === undefined || declared === undefined) {
    const [list, more] = stated.path;
    return more === undefined && SYNTAX_LISTS.has(list) && isSyntaxNode(stated, name);
  }
  const inside = { ...stated, module: found.module };
  if (declared.type === AST_NODE_TYPES.TSTypeAliasDeclaration) {
    return [{ ...inside, node: declared.typeAnnotation }];
  }
  return declared.type === AST_NODE_TYPES.TSInterfaceDeclaration
    ? memberTypes(inside, declared.body.body)
    : false;
}

function referredType(stated: Stated, node: TSESTree.TSTypeReference): Next {
  const [argument] = node.typeArguments?.params ?? [];
  if (argument === undefined) {
    return declaredType(stated, node.typeName);
  }
  const name = nameOf(node.typeName);
  if (name === 'Readonly') {
    return [{ ...stated, node: argument }];
  }
  return LISTS.has(name) && elementTypes(stated, [argument]);
}

function elementTypes({ module, path }: Stated, elements: readonly TSESTree.Node[]): Next {
  const [wanted, ...rest] = path;
  return wanted === ANY_MEMBER && elements.map((node) => ({ module, node, path: rest }));
}

function tupleType(stated: Stated, { elementTypes: elements }: TSESTree.TSTupleType): Next {
  const isFixed = elements.every(({ type }) => type !== AST_NODE_TYPES.TSRestType);
  return isFixed && (stated.path.length === 0 || elementTypes(stated, elements));
}

function shapeStep(stated: Stated): Next {
  const { node } = stated;
  if (node.type === AST_NODE_TYPES.TSTupleType) {
    return tupleType(stated, node);
  }
  if (node.type === AST_NODE_TYPES.TSArrayType) {
    return elementTypes(stated, [node.elementType]);
  }
  return node.type === AST_NODE_TYPES.TSTypeLiteral && memberTypes(stated, node.members);
}

export function statedStep(stated: Stated): Next {
  const { node } = stated;
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    const present = node.types.filter(({ type }) => !ABSENT.has(type));
    return present.length > 0 && present.map((type) => ({ ...stated, node: type }));
  }
  if (node.type === AST_NODE_TYPES.TSTypeReference) {
    return referredType(stated, node);
  }
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    const { operator, typeAnnotation } = node;
    return (
      operator === 'readonly' &&
      typeAnnotation !== undefined && [{ ...stated, node: typeAnnotation }]
    );
  }
  return shapeStep(stated);
}
