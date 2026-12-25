import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { soleDefinition } from '../../../analysis/constant-resolution.mts';
import { everyStep, type Step } from '../../../analysis/steps/every-step.mts';
import { annotationOf, declarationAt } from '../../../analysis/imported/source-modules.mts';
import type { Context } from '../../../security/security-values.mts';
import type { FileContext } from '../../../typed/node-views.mts';

type Stated = { readonly module: FileContext; readonly node: TSESTree.Node };

const MAX_STEPS = 6;

function aliased({ module, node }: Stated): Step<Stated> {
  if (node.type !== AST_NODE_TYPES.TSTypeReference || node.typeArguments !== undefined) {
    return false;
  }
  const found = declarationAt(module, node.typeName, 'type');
  const declared = found?.definition.node;
  return (
    found !== undefined &&
    declared?.type === AST_NODE_TYPES.TSTypeAliasDeclaration && [
      { module: found.module, node: declared.typeAnnotation },
    ]
  );
}

function tupleStep(stated: Stated): Step<Stated> {
  const { module, node } = stated;
  if (node.type === AST_NODE_TYPES.TSTupleType) {
    return node.elementTypes.every(({ type }) => type !== AST_NODE_TYPES.TSRestType);
  }
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    const { operator, typeAnnotation } = node;
    return (
      operator === 'readonly' &&
      typeAnnotation !== undefined && [{ module, node: typeAnnotation }]
    );
  }
  return aliased(stated);
}

export function isTuple(context: Context, target: TSESTree.Node): boolean {
  const name =
    target.type === AST_NODE_TYPES.Identifier ? soleDefinition(context, target)?.name : undefined;
  const node = name && annotationOf(name);
  return (
    node !== undefined && everyStep<Stated>({ module: context, node }, MAX_STEPS, tupleStep)
  );
}
