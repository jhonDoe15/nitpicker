const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { execFileSync } = require('node:child_process');
const ts = require('typescript');

const [engine, project, sources] = process.argv.slice(2);
const names = fs
  .readdirSync(path.join(project, sources), { recursive: true })
  .map((name) => path.posix.join(sources, String(name).replaceAll('\\', '/')))
  .filter((name) => /\.tsx?$/.test(name) && !name.includes('node_modules') && !name.endsWith('.d.ts'));
const work = fs.mkdtempSync(path.join(os.tmpdir(), 'state-'));
const listed = path.join(work, 'files.txt');
const out = path.join(work, 'state.json');
fs.writeFileSync(listed, names.join('\n'));
const flags = ['--language', 'typescript', '--project', project, '--files', listed, '--out', out];
execFileSync(engine, ['state', ...flags], { maxBuffer: 1 << 28 });
const state = JSON.parse(fs.readFileSync(out, 'utf8'));
fs.rmSync(work, { recursive: true });

const assigns = (kind) => kind >= ts.SyntaxKind.FirstAssignment && kind <= ts.SyntaxKind.LastAssignment;
const steps = [ts.SyntaxKind.PlusPlusToken, ts.SyntaxKind.MinusMinusToken];

function written(node) {
  if (ts.isBinaryExpression(node) && assigns(node.operatorToken.kind)) return node.left;
  const unary = ts.isPrefixUnaryExpression(node) || ts.isPostfixUnaryExpression(node);
  return unary && steps.includes(node.operator) ? node.operand : undefined;
}

function privateNames(node) {
  const hidden = (member) =>
    member.name &&
    (ts.isPrivateIdentifier(member.name) ||
      member.modifiers?.some((it) => it.kind === ts.SyntaxKind.PrivateKeyword));
  const found = node.members.filter((it) => ts.isPropertyDeclaration(it) && hidden(it));
  const constructor = node.members.find(ts.isConstructorDeclaration);
  found.push(...(constructor?.parameters.filter(hidden) ?? []));
  return new Set(found.map((it) => it.name.getText()));
}

function setterNames(node) {
  if (!ts.isFunctionLike(node) || !node.body || !ts.isBlock(node.body)) return new Map();
  const declarations = node.body.statements.filter(ts.isVariableStatement);
  const pairs = declarations
    .flatMap((it) => it.declarationList.declarations)
    .filter((it) => it.initializer && ts.isCallExpression(it.initializer))
    .filter((it) => /(^|\.)useState$/.test(it.initializer.expression.getText()))
    .filter((it) => ts.isArrayBindingPattern(it.name) && it.name.elements.length === 2)
    .map((it) => it.name.elements.map((element) => element.name?.getText()));
  return new Map(pairs.filter(([value]) => value).map(([value, setter]) => [setter, value]));
}

function expected(file) {
  const text = fs.readFileSync(path.join(project, file), 'utf8');
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const found = [];
  const line = (node) => source.getLineAndCharacterOfPosition(node.getStart()).line + 1;
  const visit = (node, fields, setters) => {
    if (ts.isClassLike(node)) fields = privateNames(node);
    if (setterNames(node).size > 0) setters = new Map([...setters, ...setterNames(node)]);
    const target = written(node);
    if (target && ts.isPropertyAccessExpression(target) && target.expression.kind === ts.SyntaxKind.ThisKeyword) {
      const field = target.name.getText();
      if (fields.has(field)) found.push({ field, line: line(node) });
    }
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && setters.has(node.expression.text)) {
      found.push({ field: setters.get(node.expression.text), line: line(node) });
    }
    ts.forEachChild(node, (child) => visit(child, fields, setters));
  };
  visit(source, new Set(), new Map());
  return found;
}

const counted = { listed: 0, open: 0, missed: 0 };
const reasons = {};
const read = new Map(state.files.map((file) => [file.file, file.owners]));
for (const file of names.filter((name) => read.has(name))) {
  const owners = read.get(file);
  for (const owner of owners) {
    for (const field of owner.fields) {
      const reason = field.open ?? 'closed';
      reasons[reason] = (reasons[reason] ?? 0) + 1;
    }
  }
  for (const write of expected(file)) {
    const holding = owners.filter((owner) => owner.fields.some((field) => field.name === write.field));
    if (holding.some((owner) => owner.writes.some((it) => it.field === write.field && it.line === write.line))) {
      counted.listed += 1;
    } else if (holding.some((owner) => owner.fields.some((it) => it.name === write.field && it.open))) {
      counted.open += 1;
    } else {
      counted.missed += 1;
      console.error('MISSED', file, write.line, write.field);
    }
  }
}
const unread = names.length - read.size;
console.log(JSON.stringify({ files: names.length, unread, writes: counted, fields: reasons }));
process.exit(counted.missed ? 1 : 0);
