import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-type-lookup-per-node.mts';

const ruleTester = typescriptRuleTester();
const TS =
  "import ts from 'typescript';\nimport { isIdentifier } from 'typescript';\nconst wanted = new Set();\n";
const LOOKUP = 'services.getSymbolAtLocation(node)';
const ON_NODE = `if (wanted.has(${LOOKUP})) report(node);`;

function inCreate(listeners: string): string {
  return `${TS}export const rule = { create(context) { return ${listeners}; } };`;
}

function listener(body: string): string {
  return inCreate(`{ Identifier(node) { ${body} } }`);
}

function filtered(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'beforeNameFilter' as const }] }));
}

ruleTester.run('no-type-lookup-per-node collection filters', rule, {
  valid: cases([
    listener(`const symbol = ${LOOKUP}; if (symbol) report(symbol);`),
    listener(`const symbol = ${LOOKUP}; if (wanted.has(symbol)) use(symbol);`),
    listener(`let symbol = ${LOOKUP}; if (wanted.has(symbol)) report(node);`),
    listener(`if (wanted[pick](${LOOKUP})) report(node);`),
    listener(`if (wanted.includes(${LOOKUP})) report(node);`),
    listener(`if (this.wanted.has(${LOOKUP})) report(node);`),
    listener(`if (find(${LOOKUP})) report(node);`),
    listener(`if (wanted.has(node, ${LOOKUP})) report(node);`),
    listener(`if (missing.has(${LOOKUP})) report(node);`),
    listener(`wanted.add(node); ${ON_NODE}`),
    listener(`wanted = load(); ${ON_NODE}`),
    listener('if (wanted.has(services.getSymbolAtLocation(node.other))) report(node);'),
    listener('if (wanted.has(services.getSymbolAtLocation(...node))) report(node);'),
    listener('if (wanted.has(services.getSymbolAtLocation(map.get(node)))) report(node);'),
    listener(
      'if (wanted.has(services.getSymbolAtLocation(services.other.get(node)))) report(node);',
    ),
    listener(
      'if (wanted.has(services.getSymbolAtLocation(services.esTreeNodeToTSNodeMap.get(...node)))) report(node);',
    ),
    listener(`if (node.flags || wanted.has(${LOOKUP})) report(node);`),
    listener(`if (expensive(node) && wanted.has(${LOOKUP})) report(node);`),
    listener(`expensive(node); if (node.a) { expensive(node); } if (flag) other(); ${ON_NODE}`),
    listener(`for (;;) ${ON_NODE}`),
    listener(`if (node.kind === kinds[0] && wanted.has(${LOOKUP})) report(node);`),
    listener(`if (node.kind === other && wanted.has(${LOOKUP})) report(node);`),
    listener(`return node.ok ? wanted.has(${LOOKUP}) : false;`),
    inCreate('{ Identifier: notAFunction }'),
    inCreate(`{ 1(node) { ${ON_NODE} } }`),
    inCreate(`{ [Identifier](node) { ${ON_NODE} } }`),
    `${TS}export const rule = { make(context) { return { Identifier(node) { ${ON_NODE} } }; } };`,
    `${TS}export const listeners = { Identifier(node) { ${ON_NODE} } };`,
    `${TS}const create = (context) => { return { Identifier(node) { ${ON_NODE} } }; };`,
    `${TS}function visit({ name }) { ${ON_NODE} ts.forEachChild(name, visit); }`,
    `${TS}for (node of nodes) { ${ON_NODE} }`,
    `${TS}for (const [node] of nodes) { ${ON_NODE} }`,
    `${TS}${ON_NODE}`,
  ]),
  invalid: filtered([
    listener(ON_NODE),
    listener(`if ('Identifier' === node.type && wanted.has(${LOOKUP})) report(node);`),
    listener(`const symbol = ${LOOKUP}; if (symbol && wanted.has(symbol)) report(node);`),
    listener(
      `const symbol = ${LOOKUP}; if (symbol !== undefined && wanted.has(symbol)) report(node);`,
    ),
    listener(`const symbol = ${LOOKUP}; if (Boolean(symbol) && wanted.has(symbol)) report(node);`),
    listener(`const symbol = ${LOOKUP}; if (symbol != null && wanted.has(symbol)) report(node);`),
    listener(`const symbol = ${LOOKUP}; const has = symbol ? wanted.has(symbol) : false;`),
    listener(`if (node.kind === ts.SyntaxKind.Identifier && wanted.has(${LOOKUP})) report(node);`),
    listener(`const name = node.name; report(name); ${ON_NODE}`),
    listener(
      'if (wanted.has(services.getSymbolAtLocation(services.esTreeNodeToTSNodeMap.get(node)))) report(node);',
    ),
    inCreate(`{ 'Identifier'(node) { ${ON_NODE} } }`),
    `${TS}export const rule = { create: (context) => ({ Identifier(node) { ${ON_NODE} } }) };`,
    `${TS}export const rule = { 'create'(context) { return { Identifier: (node) => { ${ON_NODE} } }; } };`,
    `${TS}export class Rule { create(context) { return { Identifier(node) { ${ON_NODE} } }; } }`,
    `${TS}ts.forEachChild(file, (node) => { if (wanted.has(services.getSymbolAtLocation(node.name))) report(node); });`,
  ]),
});
