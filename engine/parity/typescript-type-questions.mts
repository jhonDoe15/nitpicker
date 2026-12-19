import { Linter, type Rule } from 'eslint';
import { isRuleModule } from '../../shared/values/readers.mts';
import * as parser from '@typescript-eslint/parser';
import ts from 'typescript';
import { ruleModulesNamed } from '../../languages/typescript/preset/eslint-plugin/plugin-rules.mts';
import { ruleLoaders } from '../../languages/typescript/preset/eslint-plugin/rules.generated.mts';
import { readFileSync, writeFileSync, createWriteStream } from 'node:fs';

// node engine/parity/typescript-type-questions.mts <rule,rule> <tsconfig.json> <file list> <out.json>
// Runs the named plugin rules with the JavaScript compiler API and writes every question they ask the
// type checker about a node, with its answer, to <out.json>.questions.jsonl. Run it from the project folder.
import path from 'node:path';
const directoryRules = await ruleModulesNamed(Object.keys(ruleLoaders));
const [names, tsconfig, list, out] = process.argv.slice(2);
if (names === undefined || tsconfig === undefined || list === undefined || out === undefined) {
  throw new Error('usage: typescript-type-questions.mts <rule,rule> <tsconfig.json> <file list> <out.json>');
}
const root = path.dirname(tsconfig);
const parsed = ts.parseJsonConfigFileContent(ts.readConfigFile(tsconfig, ts.sys.readFile).config, ts.sys, root, undefined, tsconfig);
const t0 = Date.now();
const program = ts.createProgram(parsed.fileNames, parsed.options);
const checker = program.getTypeChecker();
console.log('program', ((Date.now() - t0) / 1000).toFixed(1), 's', ts.version);
const log = createWriteStream(out + '.questions.jsonl');
const seen = new Set<string>();
const counts: Record<string, number> = {};
let current = '';
function count(method: string): void { counts[`${current} ${method}`] = (counts[`${current} ${method}`] ?? 0) + 1; }
function where(node: ts.Node) { return [node.getSourceFile().fileName, node.getStart(), node.end, ts.SyntaxKind[node.kind]]; }
function note(method: string, node: ts.Node, answer: unknown) {
  count(method);
  const w = where(node);
  const key = method + '|' + w.join('|');
  if (seen.has(key)) return;
  seen.add(key);
  log.write(JSON.stringify([method, ...w, answer]) + '\n');
}
function symbolAnswer(symbol: ts.Symbol | undefined) {
  if (!symbol) return null;
  return [symbol.name, (symbol.declarations ?? []).map((d) => `${d.getSourceFile().fileName}:${d.getStart()}-${d.end}`)];
}
type Method = (this: unknown, ...args: unknown[]) => unknown;
const methods = checker as unknown as Record<string, unknown>;
function methodOf(name: string): Method {
  const method = methods[name];
  if (typeof method !== 'function') throw new TypeError(`the type checker has no method ${name}`);
  return method as Method;
}
function answered(name: string, answer: (result: unknown) => unknown): void {
  const original = methodOf(name).bind(checker);
  methods[name] = (node: ts.Node, ...rest: unknown[]) => { const result = original(node, ...rest); note(name, node, answer(result)); return result; };
}
const F = ts.TypeFormatFlags.NoTruncation;
for (const method of ['getTypeAtLocation', 'getContextualType', 'getTypeFromTypeNode']) {
  answered(method, (result) => { const type = result as ts.Type | undefined; return type ? [checker.typeToString(type, undefined, F), type.flags] : null; });
}
for (const method of ['getSymbolAtLocation', 'getShorthandAssignmentValueSymbol']) {
  answered(method, (result) => symbolAnswer(result as ts.Symbol | undefined));
}
answered('getResolvedSignature', (result) => { const signature = result as ts.Signature | undefined; return signature ? [checker.signatureToString(signature, undefined, F), signature.declaration ? `${signature.declaration.getSourceFile().fileName}:${signature.declaration.getStart()}-${signature.declaration.end}` : null] : null; });
for (const method of Object.keys(checker)) {
  if (typeof methods[method] !== 'function' || ['getTypeAtLocation', 'getContextualType', 'getTypeFromTypeNode', 'getSymbolAtLocation', 'getShorthandAssignmentValueSymbol', 'getResolvedSignature', 'typeToString', 'signatureToString'].includes(method)) continue;
  const original = methodOf(method);
  methods[method] = function (this: unknown, ...args: unknown[]) { count(method); return original.apply(this, args); };
}
const ruleNames = names.split(',');
const timed: Record<string, number> = {};
function timedRule(name: string, rule: unknown): Rule.RuleModule {
  if (!isRuleModule(rule)) throw new TypeError(`${name} is not an ESLint rule module`);
  return { ...rule, create(context) {
    const listeners = rule.create(context);
    return Object.fromEntries(Object.entries(listeners).map(([key, fn]) => [key, (...a: unknown[]) => { const before = current; current = name; const s = process.hrtime.bigint(); try { return (fn as Method)(...a); } finally { timed[name] = (timed[name] ?? 0) + Number(process.hrtime.bigint() - s) / 1e6; current = before; } }]));
  } };
}
const plugin = { rules: Object.fromEntries(Object.entries(directoryRules).map(([name, rule]) => [name, timedRule(name, rule)])) };
const rules = Object.fromEntries(ruleNames.map((n) => [`nitpicker/${n}`, 'error' as const]));
const linter = new Linter({ cwd: root });
const rows: [string, string, number, number, string][] = [];
const started = process.cpuUsage();
for (const file of readFileSync(list, 'utf8').split('\n').filter(Boolean)) {
  const text = readFileSync(file, 'utf8');
  const messages = linter.verify(text, [{
    files: ['**/*.ts', '**/*.tsx', '**/*.mts', '**/*.cts'],
    languageOptions: { parser, parserOptions: { programs: [program], ecmaFeatures: { jsx: file.endsWith('x') } }, sourceType: 'module' },
    linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: 'off' },
    plugins: { nitpicker: plugin },
    rules,
  }], { filename: file });
  for (const m of messages) rows.push([file, m.ruleId ?? (m.fatal ? '!fatal' : '!other'), m.line, m.column, m.message]);
}
const cpu = process.cpuUsage(started);
log.end();
writeFileSync(out, JSON.stringify({ rows, counts, timed }));
console.log(rows.length, 'rows', seen.size, 'distinct questions', ((cpu.user + cpu.system) / 1e6).toFixed(1), 'cpu-s lint');
const byRule: Record<string, number> = {};
for (const r of rows) byRule[r[1]] = (byRule[r[1]] ?? 0) + 1;
console.log(Object.entries(byRule).sort((a, b) => b[1] - a[1]).slice(0, 12));
