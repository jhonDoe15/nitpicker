import type TypeScript from 'typescript';
import { ts } from '../../../../../../typed/typescript-views.mts';

type Type = TypeScript.Type;
type Checker = TypeScript.TypeChecker;

const MOST_TYPES = 300;
const PLAIN =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.NumberLike |
  ts.TypeFlags.BigIntLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.ESSymbolLike |
  ts.TypeFlags.VoidLike |
  ts.TypeFlags.Null |
  ts.TypeFlags.Never;
const CONTAINERS = new Set([
  'Array',
  'Map',
  'Promise',
  'ReadonlyArray',
  'ReadonlyMap',
  'ReadonlySet',
  'Set',
]);
const VALUES = new Set(['ArrayBuffer', 'Date', 'Error', 'RegExp', 'URL', 'Uint8Array']);

function isBuiltIn(type: Type): boolean {
  const declarations = type.getSymbol()?.declarations ?? [];
  return declarations.some((each) => each.getSourceFile().isDeclarationFile);
}

function innerTypes(checker: Checker, type: Type): readonly Type[] | undefined {
  if (type.isUnionOrIntersection()) {
    return type.types;
  }
  const name = type.getSymbol()?.name ?? '';
  const isObject = (type.flags & ts.TypeFlags.Object) !== 0;
  if (isObject && isBuiltIn(type) && CONTAINERS.has(name)) {
    return checker.getTypeArguments(type as TypeScript.TypeReference);
  }
  if (isObject && isBuiltIn(type) && VALUES.has(name)) {
    return [];
  }
  if (checker.isTupleType(type)) {
    return checker.getTypeArguments(type as TypeScript.TypeReference);
  }
  const signatures = [...type.getCallSignatures(), ...type.getConstructSignatures()];
  return !isObject || signatures.length > 0
    ? undefined
    : [
        ...checker.getPropertiesOfType(type).map((each) => checker.getTypeOfSymbol(each)),
        ...checker.getIndexInfosOfType(type).map((each) => each.type),
      ];
}

type Contents = { readonly types: ReadonlySet<Type>; readonly isPlain: boolean };

function contentsOf(checker: Checker, node: TypeScript.Node): Contents {
  const types = new Set([checker.getTypeAtLocation(node)]);
  const opaque: Type[] = [];
  for (const type of types) {
    const inner = (type.flags & PLAIN) === 0 ? innerTypes(checker, type) : [];
    if (inner === undefined || types.size > MOST_TYPES) {
      opaque.push(type);
    }
    for (const each of types.size > MOST_TYPES ? [] : (inner ?? [])) {
      types.add(each);
    }
  }
  return { types, isPlain: opaque.length === 0 };
}

export function isPlainData(checker: Checker, node: TypeScript.Node): boolean {
  return contentsOf(checker, node).isPlain;
}

export function givesBack(
  checker: Checker,
  result: TypeScript.Node,
  creation: TypeScript.Node,
): boolean {
  const made = checker.getAwaitedType(checker.getTypeAtLocation(creation));
  const owner = made === undefined || isBuiltIn(made) ? undefined : made.getSymbol();
  const { types } = contentsOf(checker, result);
  return owner !== undefined && [...types].some((type) => type.getSymbol() === owner);
}
