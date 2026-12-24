import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-type-lookup-per-node.mts';

const ruleTester = typescriptRuleTester();
const TS =
  "import ts from 'typescript';\nimport { isIdentifier } from 'typescript';\nconst wanted = new Set();\n";

function visitor(body: string): string {
  return `${TS}function visit(node) { ${body} ts.forEachChild(node, visit); }`;
}

function early(test: string, before = ''): string {
  return visitor(
    `${before} const symbol = checker.getSymbolAtLocation(node); if (${test}) return;`,
  );
}

function after(statements: string): string {
  return visitor(`const symbol = checker.getSymbolAtLocation(node); ${statements}`);
}

function beforeTest(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'beforeTest' as const }] }));
}

ruleTester.run('no-type-lookup-per-node syntax-only tests', rule, {
  valid: cases([
    early('delete node.seen'),
    early('isWanted(...node.args)'),
    early('node.matches()'),
    early('node[pick]()'),
    early('!symbol.flags'),
    early('other', 'let other = 1;'),
    early('other', 'const other = expensive();'),
    early('other', 'declare const other: boolean;'),
    early('!isThing(node)', "import isThing = require('typescript');"),
    visitor(
      'switch (node.kind) { case 1: const symbol = checker.getSymbolAtLocation(node); if (!node.name) break; }',
    ),
    early('d', 'const a = node; const b = a; const c = b; const d = c;'),
    early('[node]'),
    early('#brand in node'),
    early('Boolean'),
    after('if (node.name) return; else other();'),
    after('if (!node.name) record(node);'),
    after('if (!node.name) { record(node); return; }'),
    after('if (!node.name) return describe(node);'),
    after('record(node);'),
    after(''),
    visitor('if (node) { const symbol = checker.getSymbolAtLocation(node); }'),
  ]),
  invalid: beforeTest([
    early('!node.name'),
    early('a', 'const a = node.name, b = 1; let c;'),
    early('node.kind === kinds[0]'),
    early('node.name === undefined'),
    early('!wanted.has(node.name)'),
    early('!node.getText().startsWith("x")'),
    early('!isIdentifier(node)'),
    early('!ts.isIdentifier(node)'),
    early('`${node.kind}` === "1"'),
    early('!node[node.key]'),
    early('!node?.name'),
    early('!node!.name'),
    early('!(node as any).name'),
    early('node.kind === 1 && node.flags'),
    early('!other', 'const other = node.name;'),
    early('!globalThing.name'),
    early('!undeclared'),
    after('if (!node.name) { { return; } }'),
    after('if (!node.name) return null;'),
    after('if (!node.name) return node.name;'),
    after('const name = node.name; if (!name) return;'),
  ]),
});
