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

function isReference(type: Type): type is TypeScript.TypeReference {
  return 'target' in type;
}

function memberTypes(checker: Checker, type: Type): readonly Type[] | undefined {
  const signatures = [...type.getCallSignatures(), ...type.getConstructSignatures()];
  const members = [
    ...checker.getPropertiesOfType(type).map((each) => checker.getTypeOfSymbol(each)),
    ...checker.getIndexInfosOfType(type).map((each) => each.type),
  ];
  return signatures.length > 0 || members.length === 0 ? undefined : members;
}

function innerTypes(checker: Checker, type: Type): readonly Type[] | undefined {
  if (type.isUnionOrIntersection()) {
    return type.types;
  }
  if ((type.flags & ts.TypeFlags.Object) === 0) {
    return undefined;
  }
  const builtIn = isBuiltIn(type) ? type.symbol.name : '';
  if (isReference(type) && (CONTAINERS.has(builtIn) || checker.isTupleType(type))) {
    return checker.getTypeArguments(type);
  }
  return VALUES.has(builtIn) ? [] : memberTypes(checker, type);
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
