import type TypeScript from 'typescript';
import type { TSESTree } from '@typescript-eslint/utils';
import { typeServices, type Context } from '../../../../security/security-values.mts';
import { hasArrayType } from '../../../../support/checked-types.mts';
import { arrayItemTypes, isNeverFalsyObject } from '../../../../support/array-items.mts';
import { ts } from '../../../../typed/typescript-views.mts';
import { hasMemberWith, isStringLike } from '../element-types.mts';
import type { LookupShape } from './lookup-shape.mts';

type Services = NonNullable<ReturnType<typeof typeServices>>;

const NULLISH = ts.TypeFlags.Undefined | ts.TypeFlags.Null | ts.TypeFlags.Void;
const PLAIN_PROPERTY = new Set<TypeScript.SyntaxKind>([
  ts.SyntaxKind.PropertySignature,
  ts.SyntaxKind.PropertyDeclaration,
  ts.SyntaxKind.PropertyAssignment,
  ts.SyntaxKind.ShorthandPropertyAssignment,
]);

function hasPlainStringKey(
  services: Services,
  item: TypeScript.Type,
  { key, keyNode }: LookupShape,
): boolean {
  const checker = services.program.getTypeChecker();
  const symbol = checker.getPropertyOfType(item, key);
  const declaration = symbol?.valueDeclaration;
  if (symbol === undefined || declaration === undefined || !PLAIN_PROPERTY.has(declaration.kind)) {
    return false;
  }
  const type = checker.getTypeOfSymbolAtLocation(
    symbol,
    services.esTreeNodeToTSNodeMap.get(keyNode),
  );
  return isStringLike(type);
}

function isKeyedObject(services: Services, item: TypeScript.Type, shape: LookupShape): boolean {
  const checker = services.program.getTypeChecker();
  return (
    !item.isUnion() && isNeverFalsyObject(checker, item) && hasPlainStringKey(services, item, shape)
  );
}

type Lookup = {
  readonly shape: LookupShape;
  readonly receiver: TSESTree.Node;
  readonly value: TSESTree.Node;
};

function isStringLookup(
  services: Services,
  item: TypeScript.Type,
  { shape, receiver, value }: Lookup,
): boolean {
  return (
    !hasMemberWith(services.getTypeAtLocation(receiver), NULLISH) &&
    isKeyedObject(services, item, shape) &&
    isStringLike(services.getTypeAtLocation(value))
  );
}

function soleItemType(context: Context, source: TSESTree.Node): TypeScript.Type | undefined {
  const items = arrayItemTypes(context, source)?.items;
  return items?.length === 1 ? items[0] : undefined;
}

export function checkedItem(context: Context, shape: LookupShape): TypeScript.Type | undefined {
  const services = typeServices(context);
  const { receiver, value } = shape;
  if (services === undefined || hasArrayType(context, receiver, false) !== 'yes') {
    return undefined;
  }
  const item = soleItemType(context, receiver);
  const holds = item !== undefined && isStringLookup(services, item, { shape, receiver, value });
  return holds ? item : undefined;
}
