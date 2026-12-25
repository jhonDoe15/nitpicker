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

function isTestBeside(fileName: string, owner: string): boolean {
  const folders = owner.split('/').slice(0, -1);
  const parts = fileName.split('/');
  const apart = parts.findIndex((part, index) => part !== folders[index]);
  const place = parts.slice(apart).join('/');
  return TEST_FOLDER.test(place) || TEST_FILE.test(place);
}

export function nameOfMaker(maker: TypeScript.Node): string | undefined {
  if (ts.isClassLike(maker) || ts.isFunctionDeclaration(maker)) {
    return maker.name?.text;
  }
  const { parent } = maker;
  return ts.isVariableDeclaration(parent) && ts.isIdentifier(parent.name)
    ? parent.name.text
    : undefined;
}

export function creationBy(reference: TypeScript.Node): Call | undefined {
  const { parent } = reference;
  return isCall(parent) && parent.expression === reference ? parent : undefined;
}

function isRenamed({ parent }: TypeScript.Node): boolean {
  return (
    (ts.isExportSpecifier(parent) || ts.isBindingElement(parent)) &&
    parent.propertyName !== undefined
  );
}

function isMention({ parent }: TypeScript.Node): boolean {
  return (
    ts.isTypeNode(parent) ||
    MENTIONING.has(parent.kind) ||
    (ts.isBinaryExpression(parent) && parent.operatorToken.kind === ts.SyntaxKind.InstanceOfKeyword)
  );
}

function isDeclaredName({ parent }: TypeScript.Node, maker: TypeScript.Node): boolean {
  return parent === maker || parent === maker.parent;
}

function isHandedOn(name: TypeScript.Node, maker: TypeScript.Node): boolean {
  const extended = ts.isExpressionWithTypeArguments(name.parent);
  return extended || isRenamed(name) || !(isMention(name) || isDeclaredName(name, maker));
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

function importedNames(file: TypeScript.SourceFile, name: string, module: string): string[] {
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
  const module = moduleNameOf(owner);
  return program
    .getSourceFiles()
    .filter((file) => isProjectSource(file, NO_PATH) && !isTestBeside(file.fileName, owner))
    .filter(({ text }) => text.includes(name) || text.includes(module))
    .flatMap((file) => {
      const names = new Set([name, ...importedNames(file, name, module)]);
      return descendantsOf(file)
        .filter((node) => ts.isIdentifier(node))
        .filter(({ text }) => names.has(text));
    });
}

function isNamedBy(
  checker: TypeScript.TypeChecker,
  node: TypeScript.Node,
  maker: TypeScript.Node,
): boolean {
  const declarations = checker.getTypeAtLocation(node).getSymbol()?.declarations ?? [];
  return declarations.some((declaration) => declaration === maker);
}

export function creationsOf(
  program: TypeScript.Program,
  maker: TypeScript.Node,
): Call[] | undefined {
  const name = nameOfMaker(maker);
  const checker = program.getTypeChecker();
  const references = name === undefined ? [] : namesIn(program, name, maker).map(referenceOf);
  const isHandedOnAsValue = references.some(
    (node) =>
      creationBy(node) === undefined && isHandedOn(node, maker) && isNamedBy(checker, node, maker),
  );
  const creations = references.flatMap((node) => {
    const creation = creationBy(node);
    return creation !== undefined && isNamedBy(checker, node, maker) ? [creation] : [];
  });
  return isHandedOnAsValue || creations.length === 0 ? undefined : creations;
}
