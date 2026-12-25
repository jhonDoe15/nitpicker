import type TypeScript from 'typescript';
import { isProjectSource } from '../../../../../program-rules/project-source-files.mts';
import { descendantsOf, ts } from '../../../../../typed/typescript-views.mts';
import { isCall, type Call } from './calls.mts';

const TEST_FOLDER =
  /(?:^|\/)(?:tests?|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__|bench|benchmarks?)\//u;
const TEST_FILE = /[.-](?:test|spec|perf|bench)\.[^/]+$/u;

const NO_PATH = /[^\s\S]/u;
const MENTIONING = new Set([
  ts.SyntaxKind.BindingElement,
  ts.SyntaxKind.ExportAssignment,
  ts.SyntaxKind.ExportSpecifier,
  ts.SyntaxKind.ImportClause,
  ts.SyntaxKind.ImportSpecifier,
  ts.SyntaxKind.PropertyAccessExpression,
  ts.SyntaxKind.QualifiedName,
]);

const MEMBERS = new Set([
  ts.SyntaxKind.MethodDeclaration,
  ts.SyntaxKind.MethodSignature,
  ts.SyntaxKind.PropertyAssignment,
  ts.SyntaxKind.PropertyDeclaration,
  ts.SyntaxKind.PropertySignature,
]);
const MOST_FILES_WITH_A_MEMBER = 300;

type Member =
  | TypeScript.MethodDeclaration
  | TypeScript.MethodSignature
  | TypeScript.PropertyAssignment
  | TypeScript.PropertyDeclaration
  | TypeScript.PropertySignature;

export type Places = {
  readonly creations: readonly Call[];
  readonly subclasses: readonly TypeScript.Node[];
};

function isTestBeside(fileName: string, owner: string): boolean {
  const folders = owner.split('/').slice(0, -1);
  const parts = fileName.split('/');
  const apart = parts.findIndex((part, index) => part !== folders[index]);
  const place = parts.slice(apart).join('/');
  return TEST_FOLDER.test(place) || TEST_FILE.test(place);
}

function isMember(node: TypeScript.Node): node is Member {
  return MEMBERS.has(node.kind);
}

function memberOf(maker: TypeScript.Node): Member | undefined {
  return ts.isClassLike(maker) ? undefined : [maker, maker.parent].find(isMember);
}

export function localNameOf(maker: TypeScript.Node): string | undefined {
  if (ts.isClassLike(maker) || ts.isFunctionDeclaration(maker)) {
    return maker.name?.text;
  }
  const { parent } = maker;
  return ts.isVariableDeclaration(parent) && ts.isIdentifier(parent.name)
    ? parent.name.text
    : undefined;
}

function nameOfMaker(maker: TypeScript.Node): string | undefined {
  const name = memberOf(maker)?.name;
  return name !== undefined && ts.isIdentifier(name) ? name.text : localNameOf(maker);
}

function calledWithHost({ parent }: TypeScript.Node): TypeScript.Node | undefined {
  return ts.isPropertyAccessExpression(parent) && /^(?:apply|call)$/u.test(parent.name.text)
    ? parent
    : undefined;
}

export function creationBy(node: TypeScript.Node): Call | undefined {
  const reference = calledWithHost(node) ?? node;
  const { parent } = reference;
  return isCall(parent) && parent.expression === reference ? parent : undefined;
}

function isRenamed({ parent }: TypeScript.Node): boolean {
  return (
    (ts.isExportSpecifier(parent) || ts.isBindingElement(parent)) &&
    parent.propertyName !== undefined
  );
}

function isBound(node: TypeScript.Node): boolean {
  return ts.isPropertyAccessExpression(node) && node.name.text === 'bind';
}

function isMention({ parent }: TypeScript.Node): boolean {
  return (
    ts.isTypeNode(parent) ||
    (MENTIONING.has(parent.kind) && !isBound(parent)) ||
    (ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.InstanceOfKeyword)
  );
}

function isDeclaredName(name: TypeScript.Node, maker: TypeScript.Node): boolean {
  const { parent } = name;
  return parent === maker || parent === maker.parent || (isMember(parent) && parent.name === name);
}

function isHandedOn(name: TypeScript.Node, maker: TypeScript.Node): boolean {
  const isSpecialised =
    ts.isExpressionWithTypeArguments(name.parent) && !ts.isHeritageClause(name.parent.parent);
  return isSpecialised || isRenamed(name) || !(isMention(name) || isDeclaredName(name, maker));
}

function subclassBy({ parent }: TypeScript.Node): TypeScript.Node | undefined {
  if (!(ts.isExpressionWithTypeArguments(parent) && ts.isHeritageClause(parent.parent))) {
    return undefined;
  }
  const { token, parent: heir } = parent.parent;
  return token === ts.SyntaxKind.ExtendsKeyword && ts.isClassLike(heir) ? heir : undefined;
}

function isPlace(name: TypeScript.Node, maker: TypeScript.Node): boolean {
  return (
    creationBy(name) !== undefined || subclassBy(name) !== undefined || isHandedOn(name, maker)
  );
}

function referenceOf(name: TypeScript.Identifier): TypeScript.Node {
  return ts.isPropertyAccessExpression(name.parent) && name.parent.name === name
    ? name.parent
    : name;
}

function moduleNameOf(fileName: string): string {
  const [file = '', folder = ''] = fileName.split('/').toReversed();
  const name = file.replace(/\.[^.]+$/u, '');
  return name === 'index' ? folder : name;
}

function importedNames(
  file: TypeScript.SourceFile,
  name: string,
  module: string | undefined,
): string[] {
  return file.statements.filter(ts.isImportDeclaration).flatMap((statement) => {
    const { importClause, moduleSpecifier } = statement;
    const isOwnModule =
      ts.isStringLiteral(moduleSpecifier) && moduleNameOf(moduleSpecifier.text) === module;
    const bindings = importClause?.namedBindings;
    const renamed =
      bindings !== undefined && ts.isNamedImports(bindings)
        ? bindings.elements.filter(({ propertyName }) => propertyName?.text === name)
        : [];
    return [
      ...(isOwnModule && importClause?.name !== undefined ? [importClause.name.text] : []),
      ...renamed.map((element) => element.name.text),
    ];
  });
}

function namesIn(
  program: TypeScript.Program,
  name: string,
  maker: TypeScript.Node,
): TypeScript.Identifier[] {
  const owner = maker.getSourceFile().fileName;
  const isOfMember = memberOf(maker) !== undefined;
  const module = isOfMember ? undefined : moduleNameOf(owner);
  const files = program
    .getSourceFiles()
    .filter((file) => isProjectSource(file, NO_PATH) && !isTestBeside(file.fileName, owner))
    .filter(({ text }) => text.includes(name) || (module !== undefined && text.includes(module)));
  if (isOfMember && files.length > MOST_FILES_WITH_A_MEMBER) {
    return [];
  }
  return files.flatMap((file) => {
    const names = new Set([name, ...importedNames(file, name, module)]);
    return descendantsOf(file)
      .filter((node) => ts.isIdentifier(node))
      .filter(({ text }) => names.has(text));
  });
}

function contractsOf(checker: TypeScript.TypeChecker, { parent }: Member): TypeScript.Type[] {
  if (ts.isObjectLiteralExpression(parent)) {
    return [checker.getContextualType(parent)].filter((type) => type !== undefined);
  }
  return [parent]
    .filter(ts.isClassLike)
    .flatMap(({ heritageClauses }) => heritageClauses ?? [])
    .flatMap(({ types }) => types)
    .map((type) => checker.getTypeAtLocation(type));
}

function isSignature(declaration: TypeScript.Declaration): boolean {
  return (
    (ts.isMethodSignature(declaration) || ts.isFunctionTypeNode(declaration)) &&
    isProjectSource(declaration.getSourceFile(), NO_PATH)
  );
}

function isBuiltCopy(declaration: TypeScript.Declaration, maker: TypeScript.Node): boolean {
  const { fileName, isDeclarationFile } = declaration.getSourceFile();
  return (
    isDeclarationFile &&
    !fileName.includes('/node_modules/') &&
    declaration.kind === maker.kind &&
    localNameOf(declaration) === localNameOf(maker) &&
    moduleNameOf(fileName.replace(/\.d\.[cm]?ts$/u, '.ts')) ===
      moduleNameOf(maker.getSourceFile().fileName)
  );
}

function standsFor(checker: TypeScript.TypeChecker, maker: TypeScript.Node, name: string) {
  const member = memberOf(maker);
  const contracts = member === undefined ? [] : contractsOf(checker, member);
  const promised = new Set<TypeScript.Node | undefined>(
    contracts.flatMap((type) => type.getProperty(name)?.declarations ?? []),
  );
  function fits(node: TypeScript.Node): boolean {
    return (
      promised.size === 0 ||
      checker.isTypeAssignableTo(checker.getTypeAtLocation(maker), checker.getTypeAtLocation(node))
    );
  }
  function declarationsAt(node: TypeScript.Node): readonly TypeScript.Declaration[] {
    const property = ts.isPropertyAccessExpression(node)
      ? checker.getSymbolAtLocation(node.name)
      : undefined;
    return [checker.getTypeAtLocation(node).getSymbol(), property].flatMap(
      (symbol) => symbol?.declarations ?? [],
    );
  }
  function isMaker(node: TypeScript.Node): boolean {
    return declarationsAt(node).some(
      (each) => each === maker || promised.has(each) || promised.has(each.parent),
    );
  }
  function mayBeMember(node: TypeScript.Node, declarations: readonly TypeScript.Declaration[]) {
    const isAny = (checker.getTypeAtLocation(node).flags & ts.TypeFlags.Any) !== 0;
    const isUnknown = (isAny || declarations.length === 0) && creationBy(node) !== undefined;
    return isUnknown || (declarations.some(isSignature) && fits(node));
  }
  function mayBeMaker(node: TypeScript.Node): boolean {
    const declarations = declarationsAt(node);
    return (
      isMaker(node) ||
      declarations.some((each) => isBuiltCopy(each, maker)) ||
      (member !== undefined && mayBeMember(node, declarations))
    );
  }
  return { isMaker, mayBeMaker };
}

export function placesOf(program: TypeScript.Program, maker: TypeScript.Node): Places | undefined {
  const name = nameOfMaker(maker);
  if (name === undefined) {
    return undefined;
  }
  const { isMaker, mayBeMaker } = standsFor(program.getTypeChecker(), maker, name);
  const references = namesIn(program, name, maker)
    .map(referenceOf)
    .filter((node) => isPlace(node, maker) && mayBeMaker(node));
  const creations = references.map(creationBy).filter((call) => call !== undefined);
  const subclasses = references.map(subclassBy).filter((found) => found !== undefined);
  const isKnown = creations.length + subclasses.length === references.length;
  return isKnown && references.some(isMaker) ? { creations, subclasses } : undefined;
}
