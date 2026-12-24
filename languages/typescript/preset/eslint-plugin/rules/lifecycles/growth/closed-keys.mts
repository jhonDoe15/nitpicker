import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { hasFixedValues } from '../../analysis/imported/closed/closed-types.mts';
import { declarationAt, type Place } from '../../analysis/imported/source-modules.mts';
import { everyStep, type Step } from '../../analysis/steps/every-step.mts';
import { nameOf, type FileContext } from '../../typed/node-views.mts';
import { unwrapExpression } from '../scope/close-scopes.mts';
import type { Binding } from '../scope/collections.mts';

type WrittenValue = TSESTree.PropertyDefinition['value'];

const MAX_STEPS = 12;
const KEYED_TYPES = new Set<string | undefined>(['Map', 'Set', 'Record']);
const CLASS_TYPE_NAMES = new Set<string | undefined>([
  'Function',
  'Type',
  'Constructor',
  'Class',
  'EntityTarget',
  'EntityClass',
]);
const CLASS_TYPES = new Set<string>(['TSConstructorType', 'TSTypeQuery']);

function lastName(name: TSESTree.EntityName): string | undefined {
  return nameOf(name.type === AST_NODE_TYPES.TSQualifiedName ? name.right : name);
}

function referenceStep({ module, node }: Place, name: TSESTree.EntityName): Step<Place> {
  if (CLASS_TYPE_NAMES.has(lastName(name)) || hasFixedValues(module, node)) {
    return true;
  }
  const declaration = declarationAt(module, name);
  const declared = declaration?.definition.node;
  return (
    declaration !== undefined &&
    declared?.type === AST_NODE_TYPES.TSTypeAliasDeclaration && [
      { module: declaration.module, node: declared.typeAnnotation },
    ]
  );
}

function keyStep(place: Place): Step<Place> {
  const { module, node } = place;
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    return node.types.map((part) => ({ module, node: part }));
  }
  return node.type === AST_NODE_TYPES.TSTypeReference
    ? referenceStep(place, node.typeName)
    : CLASS_TYPES.has(node.type) || hasFixedValues(module, node);
}

function constructedKey(value: WrittenValue): TSESTree.TypeNode | undefined {
  const made = value && unwrapExpression(value);
  return made?.type === AST_NODE_TYPES.NewExpression && KEYED_TYPES.has(nameOf(made.callee))
    ? made.typeArguments?.params[0]
    : undefined;
}

function annotatedKey(
  annotation: TSESTree.TSTypeAnnotation | undefined,
): TSESTree.TypeNode | undefined {
  const type = annotation?.typeAnnotation;
  return type?.type === AST_NODE_TYPES.TSTypeReference && KEYED_TYPES.has(nameOf(type.typeName))
    ? type.typeArguments?.params[0]
    : undefined;
}

function writtenKey({ node }: Binding): TSESTree.TypeNode | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return constructedKey(node.right);
  }
  return node.type === AST_NODE_TYPES.PropertyDefinition
    ? (constructedKey(node.value) ?? annotatedKey(node.typeAnnotation))
    : (constructedKey(node.init) ?? annotatedKey(node.id.typeAnnotation));
}

export function hasClosedKeys(module: FileContext, binding: Binding): boolean {
  const node = writtenKey(binding);
  return node !== undefined && everyStep<Place>({ module, node }, MAX_STEPS, keyStep);
}
