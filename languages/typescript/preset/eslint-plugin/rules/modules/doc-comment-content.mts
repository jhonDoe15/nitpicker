import type { TSESTree } from '@typescript-eslint/utils';
import { hasKind } from '../../../syntax/kinds/node-kinds.mts';
import {
  descriptionLines,
  docCommentProblem,
  tagsHaveContent,
} from '../../../../../../shared/rules/doc-comments/doc-comments.mts';

type Member = TSESTree.TSPropertySignature | TSESTree.TSMethodSignature;
type ExportDeclaration = TSESTree.ExportNamedDeclaration | TSESTree.ExportDefaultDeclaration;

const MEMBER_TYPES = new Set<string>(['TSPropertySignature', 'TSMethodSignature']);
const JSDOC = { blockTag: /^@[A-Za-z][\w-]*(?=[\s{]|$)/u, marker: /^\s*\*+/u };

function keyName(key: TSESTree.Node | undefined): string | undefined {
  if (hasKind(key, 'Identifier')) {
    return key.name;
  }
  return hasKind(key, 'Literal') && typeof key.value === 'string' ? key.value : undefined;
}

function isMember(node: TSESTree.Node): node is Member {
  return MEMBER_TYPES.has(node.type);
}

function declaredName(node: Member | ExportDeclaration): string | undefined {
  if (isMember(node)) {
    return keyName(node.key);
  }
  return hasKind(node.declaration, 'VariableDeclaration')
    ? soleVariableName(node.declaration)
    : identifiedName(node.declaration);
}

function soleVariableName(declaration: TSESTree.VariableDeclaration): string | undefined {
  const [declarator] = declaration.declarations;
  return declaration.declarations.length === 1 && hasKind(declarator.id, 'Identifier')
    ? declarator.id.name
    : undefined;
}

function identifiedName(declaration: ExportDeclaration['declaration']): string | undefined {
  return declaration !== null &&
    'id' in declaration &&
    declaration.id !== null &&
    'name' in declaration.id
    ? declaration.id.name
    : undefined;
}

function isExportDeclaration(node: TSESTree.Node): node is ExportDeclaration {
  return hasKind(node, 'ExportNamedDeclaration') || hasKind(node, 'ExportDefaultDeclaration');
}

function restatesName(comment: TSESTree.Comment, node: Member | ExportDeclaration): boolean {
  const problem = docCommentProblem({
    name: declaredName(node),
    lines: descriptionLines(comment.value, JSDOC),
    detailed: tagsHaveContent(comment.value, JSDOC),
  });
  return problem?.kind === 'restating';
}

function isExportedTypeMember(node: TSESTree.Node): node is Member {
  if (!isMember(node)) {
    return false;
  }
  const typeLiteral = node.parent;
  const alias = typeLiteral.parent;
  return (
    hasKind(typeLiteral, 'TSTypeLiteral') &&
    hasKind(alias, 'TSTypeAliasDeclaration') &&
    isExportDeclaration(alias.parent)
  );
}

/** Whether a doc comment only repeats the name of the exported declaration or type member after it. */
export function isRestatingComment(comment: TSESTree.Comment, node: TSESTree.Node): boolean {
  return (isExportDeclaration(node) || isExportedTypeMember(node)) && restatesName(comment, node);
}
