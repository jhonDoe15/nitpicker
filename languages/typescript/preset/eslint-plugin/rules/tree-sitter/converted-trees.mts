import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { declaredTypeOf, memberKey } from '../analysis/imported/declared-types.mts';
import { nameOf, type FileContext } from '../typed/node-views.mts';
import { grammarPackagesInSource, isTreeSitterBinding } from './tree-sitter-module.mts';

const PARSER_NODE_MEMBERS = new Set<string | undefined>([
  'child',
  'childCount',
  'firstChild',
  'namedChild',
  'namedChildCount',
  'nextSibling',
  'text',
  'childForFieldName',
  'descendantsOfType',
  'endIndex',
  'endPosition',
  'hasError',
  'isError',
  'isMissing',
  'namedChildren',
  'startIndex',
  'startPosition',
]);

function isParserNodeMember(member: TSESTree.TypeElement): boolean {
  const name = memberKey(member);
  return (
    PARSER_NODE_MEMBERS.has(name) ||
    (name === 'type' &&
      member.type === AST_NODE_TYPES.TSPropertySignature &&
      member.typeAnnotation?.typeAnnotation.type === AST_NODE_TYPES.TSStringKeyword)
  );
}

export function readsConvertedTree(
  file: FileContext,
  { object, property }: TSESTree.MemberExpression,
): boolean {
  const declared = declaredTypeOf(file, object);
  if (declared === undefined) {
    return false;
  }
  if ('package' in declared) {
    const { package: name } = declared;
    return !isTreeSitterBinding(name) && grammarPackagesInSource(name).length === 0;
  }
  return (
    declared.members.some((member) => memberKey(member) === nameOf(property)) &&
    !declared.members.some(isParserNodeMember)
  );
}
