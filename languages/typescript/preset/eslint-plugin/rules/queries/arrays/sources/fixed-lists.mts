import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, soleDefinition } from '../../../analysis/constant-resolution.mts';
import { isFixedCollection } from '../../../concurrency/collections/fixed-collections.mts';
import { unwrapped, type Context } from '../../../security/security-values.mts';
import { growthsOf, isNamedConstant } from '../grown-lists.mts';

const { DefinitionType } = TSESLint.Scope;
const MAX_CHOICES = 8;

/** Whether the code fixes the size of the list, also when it picks one of several fixed lists. */
export function isFixedList(context: Context, list: TSESTree.Node): boolean {
  const choices = [list];
  for (const choice of choices) {
    const name = unwrapped(choice);
    if (name.type === AST_NODE_TYPES.Identifier && growthsOf(context, name).length > 0) {
      return false;
    }
    const value = unwrapped(resolveConstant(context, name));
    if (value.type === AST_NODE_TYPES.ConditionalExpression && choices.length < MAX_CHOICES) {
      choices.push(value.consequent, value.alternate);
    } else if (!isFixedCollection(context, value)) {
      return false;
    }
  }
  return true;
}

/** Whether `node` names a constant of another file, as in `ROLES` or `roles.ADMIN_ROLES`. */
export function isImportedConstant(context: Context, node: TSESTree.Node): boolean {
  const isImported =
    node.type === AST_NODE_TYPES.MemberExpression ||
    (node.type === AST_NODE_TYPES.Identifier &&
      soleDefinition(context, node)?.type === DefinitionType.ImportBinding);
  return isImported && isNamedConstant(node);
}
