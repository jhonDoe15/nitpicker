import type TypeScript from 'typescript';
import { ts } from '../../syntax/typed.mts';
import { entryOfNodeOrType, isUntyped, normalizedTypeText } from '../../types/type-lookup.mts';
import type { Fact, Scope, Site, SiteNode, TypeEntry } from '../../design-types.mts';

function parameterType(
  scope: Scope,
  parameter: TypeScript.ParameterDeclaration,
  typeNode: TypeScript.TypeNode | undefined,
): TypeScript.Type | undefined {
  const { checker } = scope;
  if (typeNode !== undefined) {
    return checker.getTypeFromTypeNode(typeNode);
  }
  const infers = parameter.initializer !== undefined || scope.site.callback === true;
  const type = infers ? checker.getTypeAtLocation(parameter) : undefined;
  return type === undefined || isUntyped(checker, type) ? undefined : type;
}

export function parameterInfo(
  scope: Scope,
  parameter: TypeScript.ParameterDeclaration,
): { entry?: TypeEntry | undefined; text?: string | undefined } {
  const typeNode = ts.getEffectiveTypeAnnotationNode(parameter);
  const type = parameterType(scope, parameter, typeNode);
  if (type === undefined) {
    return {};
  }
  const entry = entryOfNodeOrType(scope, { typeNode, type });
  return { entry, text: entry?.id ?? normalizedTypeText(scope.checker, type) };
}

function parameterName(parameter: TypeScript.ParameterDeclaration, index: number): string {
  return ts.isIdentifier(parameter.name) ? parameter.name.text : `arg${String(index)}`;
}

export function declaredParameters(node: SiteNode): TypeScript.ParameterDeclaration[] {
  return node.parameters.filter(
    (parameter) => !(ts.isIdentifier(parameter.name) && parameter.name.text === 'this'),
  );
}

export function acceptsPosition(site: Site, position: number): boolean {
  const parameters = declaredParameters(site.node);
  return position < parameters.length || parameters.at(-1)?.dotDotDotToken !== undefined;
}

export function paramFacts(scope: Scope, node: SiteNode): Fact[] {
  return declaredParameters(node).map((parameter, index) => {
    const { text: type } = parameterInfo(scope, parameter);
    const isOptional = parameter.questionToken !== undefined || parameter.initializer !== undefined;
    return {
      name: parameterName(parameter, index),
      ...(type === undefined ? {} : { type }),
      ...(parameter.dotDotDotToken === undefined ? {} : { variadic: true }),
      ...(isOptional ? { optional: true } : {}),
      ...(ts.isIdentifier(parameter.name) ? {} : { pattern: true }),
    };
  });
}

const KEYWORD_TYPES = new Set([
  ts.SyntaxKind.StringKeyword,
  ts.SyntaxKind.NumberKeyword,
  ts.SyntaxKind.BooleanKeyword,
  ts.SyntaxKind.VoidKeyword,
  ts.SyntaxKind.AnyKeyword,
  ts.SyntaxKind.UnknownKeyword,
  ts.SyntaxKind.NeverKeyword,
  ts.SyntaxKind.BigIntKeyword,
]);

export function declaredReturnType(scope: Scope, node: SiteNode): string | undefined {
  const { checker } = scope;
  const documented =
    node.flags & ts.NodeFlags.JavaScriptFile ? ts.getJSDocReturnType(node) : undefined;
  const annotation = node.type ?? documented;
  if (annotation === undefined) {
    return undefined;
  }
  if (KEYWORD_TYPES.has(annotation.kind)) {
    return ts.tokenToString(annotation.kind);
  }
  const type = checker.getTypeFromTypeNode(annotation);
  const entry = entryOfNodeOrType(scope, { typeNode: annotation, type });
  return entry?.id ?? normalizedTypeText(checker, type);
}

export function genericSignature(node: TypeScript.Node): string | undefined {
  const written = (type: TypeScript.TypeNode | undefined): string =>
    type?.getText().replaceAll(/\s/g, '') ?? '';
  const { parameters = [], type } = node as Partial<TypeScript.SignatureDeclaration>;
  const joined = [
    ...parameters
      .filter((parameter) => parameter.name.getText() !== 'this')
      .map((parameter) => written(parameter.type ?? ts.getJSDocType(parameter))),
    written(type ?? ts.getJSDocReturnType(node)),
  ].join(';');
  return joined.includes('<') ? joined : undefined;
}
