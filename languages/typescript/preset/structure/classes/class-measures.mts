import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import { syntaxChildren } from '../../syntax/children.mts';

const ts = typescriptApi();

export type ClassMeasure = {
  readonly file: string;
  readonly source: string;
  readonly name: string;
  readonly local: string | undefined;
  readonly start: number;
  readonly kind: 'class';
  readonly methods: number;
  readonly fields: number;
  readonly extends: string | undefined;
  readonly base: string | undefined;
};

type ClassNode = TypeScript.ClassDeclaration | TypeScript.ClassExpression;

type KeywordMember = TypeScript.MethodDeclaration | TypeScript.PropertyDeclaration;

function hasKeyword(member: KeywordMember, kind: TypeScript.SyntaxKind): boolean {
  return member.modifiers?.some((modifier) => modifier.kind === kind) === true;
}

function isOverloadSignature(
  member: TypeScript.ClassElement,
  next: TypeScript.ClassElement | undefined,
) {
  return (
    ts.isMethodDeclaration(member) &&
    member.body === undefined &&
    !hasKeyword(member, ts.SyntaxKind.AbstractKeyword) &&
    next !== undefined &&
    ts.isMethodDeclaration(next) &&
    next.name.getText() === member.name.getText()
  );
}

function countsAsMethod(
  member: TypeScript.ClassElement,
  next: TypeScript.ClassElement | undefined,
) {
  return (
    ts.isGetAccessorDeclaration(member) ||
    ts.isSetAccessorDeclaration(member) ||
    (ts.isMethodDeclaration(member) && !isOverloadSignature(member, next))
  );
}

function forwardedCall(member: TypeScript.MethodDeclaration): TypeScript.Expression | undefined {
  const [statement, ...rest] = member.body?.statements ?? [];
  if (statement === undefined || rest.length > 0) {
    return undefined;
  }
  return ts.isReturnStatement(statement) || ts.isExpressionStatement(statement)
    ? statement.expression
    : undefined;
}

function declaredType(node: ClassNode, field: string): string | undefined {
  const declared = node.members.flatMap(
    (member): (TypeScript.ParameterDeclaration | TypeScript.PropertyDeclaration)[] => {
      if (ts.isConstructorDeclaration(member)) {
        return [...member.parameters];
      }
      return ts.isPropertyDeclaration(member) ? [member] : [];
    },
  );
  const type = declared.find(({ name }) => name.getText() === field)?.type;
  return type !== undefined && ts.isTypeReferenceNode(type) ? type.typeName.getText() : undefined;
}

type FieldCall = { readonly field: string; readonly method: string; readonly passed: string };

function fieldCall(call: TypeScript.Expression | undefined): FieldCall | undefined {
  if (call === undefined || !ts.isCallExpression(call)) {
    return undefined;
  }
  const { expression: called } = call;
  if (!(
    ts.isPropertyAccessExpression(called) && ts.isPropertyAccessExpression(called.expression)
  )) {
    return undefined;
  }
  const { expression: owner, name: field } = called.expression;
  const passed = call.arguments.map((argument) => argument.getText()).join();
  return owner.kind === ts.SyntaxKind.ThisKeyword
    ? { field: field.text, method: called.name.text, passed }
    : undefined;
}

function forwardsTo(member: TypeScript.ClassElement): string | undefined {
  if (
    !ts.isMethodDeclaration(member) ||
    hasKeyword(member, ts.SyntaxKind.StaticKeyword) ||
    !member.parameters.every(({ name }) => ts.isIdentifier(name))
  ) {
    return undefined;
  }
  const call = fieldCall(forwardedCall(member));
  const same =
    call?.method === member.name.getText() &&
    call.passed === member.parameters.map(({ name }) => name.getText()).join();
  return same ? call.field : undefined;
}

function contracts(node: ClassNode): ReadonlySet<string> {
  const clauses = (node.heritageClauses ?? []).filter(
    (clause) => clause.token === ts.SyntaxKind.ImplementsKeyword,
  );
  return new Set(
    clauses.flatMap((clause) => clause.types.map((type) => type.expression.getText())),
  );
}

function methodCount(node: ClassNode): number {
  const members = [...node.members];
  const implemented = contracts(node);
  function decorates(member: TypeScript.ClassElement): boolean {
    const field = forwardsTo(member);
    const type = field === undefined ? undefined : declaredType(node, field);
    return type !== undefined && implemented.has(type);
  }
  return members.filter(
    (member, index) => countsAsMethod(member, members[index + 1]) && !decorates(member),
  ).length;
}

function isParameterProperty(parameter: TypeScript.ParameterDeclaration): boolean {
  return (ts.getModifiers(parameter) ?? []).some(
    (modifier) =>
      modifier.kind === ts.SyntaxKind.PublicKeyword ||
      modifier.kind === ts.SyntaxKind.ProtectedKeyword ||
      modifier.kind === ts.SyntaxKind.PrivateKeyword ||
      modifier.kind === ts.SyntaxKind.ReadonlyKeyword ||
      modifier.kind === ts.SyntaxKind.OverrideKeyword,
  );
}

function instanceFields(members: readonly TypeScript.ClassElement[]): number {
  const declared = members.filter(
    (member) =>
      ts.isPropertyDeclaration(member) && !hasKeyword(member, ts.SyntaxKind.StaticKeyword),
  );
  const constructors = members.filter(
    (member): member is TypeScript.ConstructorDeclaration =>
      ts.isConstructorDeclaration(member) && member.body !== undefined,
  );
  const parameterProperties = constructors.flatMap((member) =>
    member.parameters.filter((parameter) => isParameterProperty(parameter)),
  );
  return declared.length + parameterProperties.length;
}

function baseExpression(node: ClassNode): TypeScript.ExpressionWithTypeArguments | undefined {
  return node.heritageClauses
    ?.find((clause) => clause.token === ts.SyntaxKind.ExtendsKeyword)
    ?.types.at(0);
}

function localName(node: ClassNode): string | undefined {
  if (node.name !== undefined) {
    return node.name.text;
  }
  const owner = node.parent;
  return ts.isVariableDeclaration(owner) && ts.isIdentifier(owner.name)
    ? owner.name.text
    : undefined;
}

const NAME_PATH = /^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*$/u;

function measure(
  node: ClassNode,
  [file, source]: readonly [string, string],
  sourceFile: TypeScript.SourceFile,
): ClassMeasure {
  const members = [...node.members];
  const local = localName(node);
  const base = baseExpression(node);
  return {
    file,
    source,
    name: local ?? '<anonymous>',
    local,
    start: sourceFile.getLineAndCharacterOfPosition(node.getStart(sourceFile)).line + 1,
    kind: 'class',
    methods: methodCount(node),
    fields: instanceFields(members),
    extends: base?.getText(sourceFile),
    base:
      base !== undefined && NAME_PATH.test(base.expression.getText())
        ? base.expression.getText()
        : undefined,
  };
}

export function measureClasses(
  sourceFile: TypeScript.SourceFile,
  names: readonly [file: string, source: string],
): ClassMeasure[] {
  return [...depthFirst<TypeScript.Node>(sourceFile, syntaxChildren)]
    .filter((node) => ts.isClassDeclaration(node) || ts.isClassExpression(node))
    .map((node) => measure(node, names, sourceFile));
}
