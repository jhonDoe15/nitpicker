import { readFileSync } from 'node:fs';
import path from 'node:path';
import ts from 'typescript';

type Call = { readonly file: string; readonly line: number };
type Fact = {
  readonly file: string;
  readonly line: number;
  readonly name: string;
  readonly incomplete: string | null;
  readonly calls: readonly Call[];
};

const [project = '.', listFile = '', factsFile = ''] = process.argv.slice(2);
const root = path.resolve(project);
const files = readFileSync(listFile, 'utf8').split(/\r?\n/u).filter(Boolean);
const facts = (JSON.parse(readFileSync(factsFile, 'utf8')) as { functions: Fact[] }).functions;
const config = ts.readConfigFile(path.join(root, 'tsconfig.json'), (file) => ts.sys.readFile(file));
const own = ts.parseJsonConfigFileContent(config.config ?? {}, ts.sys, root).options;
const program = ts.createProgram(
  files.map((file) => path.join(root, file)),
  {
    ...own,
    ignoreDeprecations: '6.0',
    allowJs: true,
    checkJs: false,
    noEmit: true,
    jsx: ts.JsxEmit.Preserve,
    module: own.module ?? ts.ModuleKind.NodeNext,
    moduleResolution: own.moduleResolution ?? ts.ModuleResolutionKind.NodeNext,
    allowImportingTsExtensions: true,
    target: ts.ScriptTarget.ESNext,
  },
);
const checker = program.getTypeChecker();
const listed = new Set(files);
const complete = new Map(
  facts
    .filter((fact) => fact.incomplete === null)
    .map((fact) => [`${fact.file}:${String(fact.line)}:${fact.name}`, fact]),
);

function lineOf(node: ts.Node): number {
  return node.getSourceFile().getLineAndCharacterOfPosition(node.getStart()).line + 1;
}

function nameOf(file: ts.SourceFile): string {
  return path.relative(root, file.fileName).replaceAll('\\', '/');
}

function factOf(declaration: ts.Declaration): Fact | undefined {
  if (!ts.isFunctionDeclaration(declaration) && !ts.isVariableDeclaration(declaration)) {
    return undefined;
  }
  const name = ts.getNameOfDeclaration(declaration);
  if (name !== undefined && !ts.isIdentifier(name)) {
    return undefined;
  }
  const file = nameOf(declaration.getSourceFile());
  return complete.get(`${file}:${String(lineOf(name ?? declaration))}:${name?.text ?? 'default'}`);
}

function symbolOf(node: ts.Identifier): ts.Symbol | undefined {
  const symbol = ts.isShorthandPropertyAssignment(node.parent)
    ? checker.getShorthandAssignmentValueSymbol(node.parent)
    : checker.getSymbolAtLocation(node);
  return symbol !== undefined && (symbol.flags & ts.SymbolFlags.Alias) !== 0
    ? checker.getAliasedSymbol(symbol)
    : symbol;
}

function isNaming(node: ts.Identifier): boolean {
  const { parent } = node;
  if (ts.isImportSpecifier(parent) || ts.isExportSpecifier(parent) || ts.isImportClause(parent)) {
    return true;
  }
  if (ts.isExportAssignment(parent)) {
    return true;
  }
  const declares =
    ts.isFunctionDeclaration(parent) ||
    ts.isFunctionExpression(parent) ||
    ts.isVariableDeclaration(parent);
  return declares && parent.name === node;
}

function callLine(node: ts.Identifier): number {
  let current: ts.Node = node;
  while (ts.isPropertyAccessExpression(current.parent) && current.parent.name === current) {
    current = current.parent;
  }
  while (ts.isNonNullExpression(current.parent) || ts.isParenthesizedExpression(current.parent)) {
    current = current.parent;
  }
  const { parent } = current;
  return lineOf(ts.isCallExpression(parent) && parent.expression === current ? parent : node);
}

const missed: string[] = [];
const matched = new Set<string>();
let references = 0;

function visit(node: ts.Node): void {
  if (ts.isIdentifier(node) && !isNaming(node)) {
    for (const declaration of symbolOf(node)?.declarations ?? []) {
      const fact = factOf(declaration);
      if (fact === undefined) {
        continue;
      }
      references += 1;
      const file = nameOf(node.getSourceFile());
      const line = callLine(node);
      const key = `${fact.file}:${String(fact.line)}:${fact.name}`;
      matched.add(key);
      if (!fact.calls.some((call) => call.file === file && call.line === line)) {
        missed.push(`${key} <- ${file}:${String(line)}`);
      }
    }
  }
  ts.forEachChild(node, visit);
}

for (const source of program.getSourceFiles()) {
  if (listed.has(nameOf(source))) {
    visit(source);
  }
}

const unconfirmed = [...complete].filter(
  ([key, fact]) => fact.calls.length > 0 && !matched.has(key),
);
console.log(
  JSON.stringify(
    {
      completeFunctions: complete.size,
      referencesChecked: references,
      missedByEngine: missed.length,
      withCallsTheCompilerDoesNotSee: unconfirmed.length,
      missed: missed.slice(0, 40),
      unconfirmed: unconfirmed.slice(0, 20).map(([key]) => key),
    },
    undefined,
    2,
  ),
);
process.exitCode = missed.length === 0 && unconfirmed.length === 0 && references > 0 ? 0 : 1;
