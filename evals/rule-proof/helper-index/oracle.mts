import { readFileSync } from 'node:fs';
import path from 'node:path';
import ts from 'typescript';

type Call = { readonly from: string; readonly may: string; readonly import: string | null };
type Group = { readonly members: readonly string[]; readonly calls: readonly Call[] };
type Row = {
  readonly id: string;
  readonly shape: string;
  readonly result: string | null;
  readonly guard?: string;
  readonly instance?: boolean;
  readonly identity?: boolean;
  readonly generated?: boolean;
};
type Facts = { readonly helpers: readonly Row[]; readonly groups: readonly Group[] };
type Found = { readonly id: string; readonly key: string };

const [project = '.', listFile = '', factsFile = ''] = process.argv.slice(2);
const root = path.resolve(project);
const files = readFileSync(listFile, 'utf8').split(/\r?\n/u).filter(Boolean);
const facts = JSON.parse(readFileSync(factsFile, 'utf8')) as Facts;

function parsed(file: string): ts.SourceFile {
  const text = readFileSync(path.join(root, file), 'utf8');
  return ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
}

function importedNames(file: string, source: ts.SourceFile): Map<string, string> {
  const found = new Map<string, string>();
  for (const node of source.statements) {
    if (!ts.isImportDeclaration(node) || !ts.isStringLiteral(node.moduleSpecifier)) continue;
    const from = node.moduleSpecifier.text;
    const target = from.startsWith('.') ? path.posix.join(path.posix.dirname(file), from) : from;
    const bindings = node.importClause?.namedBindings;
    if (node.importClause?.name) found.set(node.importClause.name.text, `${target}#default`);
    if (bindings && ts.isNamespaceImport(bindings)) found.set(bindings.name.text, `${target}#*`);
    if (!bindings || !ts.isNamedImports(bindings)) continue;
    for (const one of bindings.elements)
      found.set(one.name.text, `${target}#${(one.propertyName ?? one.name).text}`);
  }
  return found;
}

function declaredNames(source: ts.SourceFile): Set<string> {
  const found = new Set<string>();
  for (const node of source.statements) {
    if (ts.isVariableStatement(node)) {
      for (const one of node.declarationList.declarations) found.add(one.name.getText());
    } else if ('name' in node && node.name) found.add((node.name as ts.Node).getText());
  }
  return found;
}

function bodyKey(body: ts.Node, meaning: (name: string) => string): string {
  const words: string[] = [];
  const walk = (node: ts.Node): void => {
    if (ts.isIdentifier(node)) {
      const member = ts.isPropertyAccessExpression(node.parent) && node.parent.name === node;
      words.push(member ? node.text : meaning(node.text));
    } else if (node.getChildCount() === 0) {
      words.push(ts.isStringLiteral(node) ? JSON.stringify(node.text) : node.getText());
    } else for (const child of node.getChildren()) walk(child);
  };
  const only = ts.isBlock(body) && body.statements.length === 1 ? body.statements[0] : undefined;
  walk(only && ts.isReturnStatement(only) && only.expression ? only.expression : body);
  return words.join(' ');
}

function boundNames(declaration: ts.Node): Map<string, string> {
  const bound = new Map<string, string>();
  const declare = (node: ts.Node): void => {
    const binds =
      ts.isParameter(node) || ts.isVariableDeclaration(node) || ts.isBindingElement(node);
    if (binds && ts.isIdentifier(node.name)) bound.set(node.name.text, `$${String(bound.size)}`);
    ts.forEachChild(node, declare);
  };
  declare(declaration);
  return bound;
}

function functionsOf(file: string): Found[] {
  const source = parsed(file);
  const imports = importedNames(file, source);
  const locals = declaredNames(source);
  const found: Found[] = [];
  const add = (name: string, declaration: ts.FunctionLikeDeclaration): void => {
    if (!declaration.body) return;
    const bound = boundNames(declaration);
    const meaning = (word: string): string =>
      bound.get(word) ?? imports.get(word) ?? (locals.has(word) ? `${file}#${word}` : word);
    const types = declaration.parameters
      .map((one) => `${one.type?.getText() ?? '?'}=${one.initializer?.getText() ?? ''}`)
      .join(',');
    found.push({ id: `${file}#${name}`, key: `${types}|${bodyKey(declaration.body, meaning)}` });
  };
  for (const node of source.statements) {
    if (ts.isFunctionDeclaration(node) && node.name) add(node.name.text, node);
    if (!ts.isVariableStatement(node)) continue;
    for (const one of node.declarationList.declarations) {
      const value = one.initializer;
      if (value && (ts.isArrowFunction(value) || ts.isFunctionExpression(value)))
        add(one.name.getText(), value);
    }
  }
  return found;
}

function comparable(left: Row | undefined, right: Row | undefined): boolean {
  const usable = (row: Row) =>
    row.shape === 'logic' && !row.instance && !row.identity && !row.generated;
  if (!left || !right || !usable(left) || !usable(right)) return false;
  if ((left.guard ?? '') !== (right.guard ?? '')) return false;
  return !left.result || !right.result || left.result === right.result;
}

function missedPairs(): string[] {
  const rows = new Map(facts.helpers.map((row) => [row.id, row]));
  const groupOf = new Map(
    facts.groups.flatMap((group, at) => group.members.map((member) => [member, at] as const)),
  );
  const alike = Map.groupBy(files.flatMap(functionsOf), (found) => found.key);
  return [...alike.values()].flatMap((same) =>
    same.flatMap((one, at) =>
      same
        .slice(at + 1)
        .filter((other) => comparable(rows.get(one.id), rows.get(other.id)))
        .filter((other) => !groupOf.has(one.id) || groupOf.get(one.id) !== groupOf.get(other.id))
        .map((other) => `${one.id} ${other.id}`),
    ),
  );
}

function suggestedImports(): Map<string, string[]> {
  const added = new Map<string, string[]>();
  const calls = facts.groups.flatMap((group) => group.calls);
  calls.forEach((call, count) => {
    const written = /^(?:default as )?(\S+) from '(.+)'$/u.exec(call.import ?? '');
    if (!written) return;
    const [, name = '', specifier = ''] = written;
    const holder = call.import?.startsWith('default as ') ? 'default' : (name.split('.')[0] ?? '');
    const local = `__h${String(count)}`;
    const file = path.join(root, call.from.split('#')[0] ?? '');
    const lines = added.get(file) ?? [];
    lines.push(`import { ${holder} as ${local} } from '${specifier}';`);
    lines.push(`export type __P${String(count)} = typeof ${local};`);
    added.set(file, lines);
  });
  return added;
}

function diagnostics(added: Map<string, string[]>): string[] {
  const config = ts.readConfigFile(path.join(root, 'tsconfig.json'), (file) =>
    ts.sys.readFile(file),
  );
  const own = ts.parseJsonConfigFileContent(config.config ?? {}, ts.sys, root);
  const host = ts.createCompilerHost(own.options);
  const read = host.readFile.bind(host);
  host.readFile = (file) => {
    const text = read(file);
    const lines = added.get(path.resolve(file));
    return text === undefined || !lines ? text : `${text}\n${lines.join('\n')}\n`;
  };
  const program = ts.createProgram(own.fileNames, { ...own.options, noEmit: true }, host);
  return [...added.keys()].flatMap((file) => {
    const source = program.getSourceFile(file);
    if (!source) return [`${file}: not in the program`];
    return program
      .getSemanticDiagnostics(source)
      .map((one) => `${file}: ${ts.flattenDiagnosticMessageText(one.messageText, ' ')}`);
  });
}

const added = suggestedImports();
const count = [...added.values()].reduce((sum, lines) => sum + lines.length / 2, 0);
const missed = missedPairs();
const broken = diagnostics(added);
process.stdout.write(`equal bodies the index did not group: ${String(missed.length)}\n`);
for (const pair of missed) process.stdout.write(`  ${pair}\n`);
process.stdout.write(`suggested imports that do not compile: ${String(broken.length)}`);
process.stdout.write(` of ${String(count)}\n`);
for (const problem of broken) process.stdout.write(`  ${problem}\n`);
