import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-recursive-walk-per-visited-node.mts';

const tester = typescriptRuleTester();

const TYPES = `type Tree = { kind: string; text: string; parent?: Tree; children: Tree[] };
declare const ts: { forEachChild(node: Tree, visit: (child: Tree) => void): void };
declare function use(value: unknown): void;`;

const SIZE = `function size(node: Tree): number {
  let total = 1;
  for (const child of node.children) total += size(child);
  return total;
}`;

const WALK = { messageId: 'walkPerNode' as const, data: { helper: 'size' } };
const CLIMB = { messageId: 'climbPerNode' as const };

tester.run('no-recursive-walk-per-visited-node', rule, {
  valid: [
    `${TYPES}\n${SIZE}\nexport function visit(node: Tree): void {
      if (node.parent?.kind === node.kind) { ts.forEachChild(node, visit); return; }
      use(size(node)); ts.forEachChild(node, visit); }`,
    `${TYPES}\nconst sizes = new Map<Tree, number>();
    function size(node: Tree): number {
      const known = sizes.get(node); if (known !== undefined) return known;
      let total = 1; for (const child of node.children) total += size(child);
      sizes.set(node, total); return total; }
    export function visit(node: Tree): void {
        use(size(node)); ts.forEachChild(node, visit); }`,
    `${TYPES}\nfunction label(node: Tree): string { return node.text.trim(); }
    export function visit(node: Tree): void { use(label(node)); ts.forEachChild(node, visit); }`,
    `${TYPES}\n${SIZE}\nexport function report(node: Tree): void { use(size(node)); }`,
    `${TYPES}\n${SIZE}\nexport const rule = { create() { return {
      BinaryExpression(node: Tree) { use(size(node)); return false; } }; } };`,
    `${TYPES}\nexport function visit(node: Tree): void {
      let current: Tree | undefined = node;
      while (current) { if (current.kind === "fn") break; current = current.parent; }
      ts.forEachChild(node, visit); }`,
    `${TYPES}\nexport function visit(node: Tree): void {
      let current: Tree | undefined = node;
      while (current && current.kind !== "fn") { current = current.parent; }
      use(current); ts.forEachChild(node, visit); }`,
    `${TYPES}\n${SIZE}\nexport function visit(node: Tree): void {
      ts.forEachChild(node, visit); use(size(node.children[0] as Tree)); }`,
    `${TYPES}\n${SIZE}\nexport function retry(node: Tree): void { setTimeout(retry, 10); use(size(node)); }
    declare function setTimeout(fn: unknown, ms: number): void;`,
    `${TYPES}\nexport class Printer { visitBinary(node: Tree): void { use(this.size(node)); }
      size(node: Tree): number { return node.children.reduce((sum, child) => sum + this.size(child), 1); } }`,
    `${TYPES}\nfunction gcd(a: number, b: number): number { return b === 0 ? a : gcd(b, a % b); }
    export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2) + gcd(n, 3); }`,
    `${TYPES}\n${SIZE}\ndeclare class ActionListener {}
    export class Menu extends ActionListener { exitApplication(node: Tree): void { use(size(node)); } }`,
    `${TYPES}\n${SIZE}\ndeclare class TreeVisitor {}
    export class Holder extends TreeVisitor { set visitTarget(node: Tree) { use(size(node)); } }`,
    `${TYPES}\nfunction drain(node: Tree, left: number): void { if (left > 0) drain(node, left - 1); }
    export function visit(node: Tree): void { drain(node, 3); ts.forEachChild(node, visit); }`,
    `${TYPES}\n${SIZE}\ndeclare function traverse(ast: Tree, visitor: object): void;
    export function run(ast: Tree): void {
      traverse(ast, { ["enter"](path: { node: Tree }) { use(size(path.node)); } });
      traverse(ast, { "exit"(path: { node: Tree }) { use(size(path.node)); } }); }`,
    `${TYPES}\n${SIZE}\ndeclare const walkers: Record<string, (ast: Tree, visitor: object) => void>;
    export function run(ast: Tree): void {
      walkers["simple"](ast, { Identifier(node: Tree) { use(size(node)); } }); }`,
    `${TYPES}\n${SIZE}\nexport class Rule { ["create"]() { return {
      BinaryExpression(node: Tree) { use(size(node)); } }; } }`,
    `${TYPES}\n${SIZE}\ndeclare const kinds: Record<string, new () => object>;
    export class Printer extends kinds["TreeVisitor"] { visitBinary(node: Tree): void { use(size(node)); } }`,
    `${TYPES}\n${SIZE}\nexport function visit(node: Tree): void {
      use(size(node)); ts["forEachChild"](node, visit); }`,
    `${TYPES}\nfunction size(node: Tree): number {
      let total = 1; const box = { item: node };
      for (box.item of node.children) total += size(box.item);
      for (const { text } of node.children) use(text);
      node.children.forEach(({ kind }) => use(kind));
      return total; }
    export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); }`,
    `${TYPES}\nexport function visit(node: Tree, stop: Tree): void {
      let current: Tree | undefined = node; let depth = 0;
      for (let step = node.parent; ; step = step.parent) { if (step === undefined) break; }
      while (current !== stop) { current = current?.parent; }
      while (depth < 3) { depth += 1; current = current?.parent; }
      while (stop !== undefined) { current = current?.parent; }
      use(current); ts.forEachChild(node, visit); }`,
  ],
  invalid: [
    {
      code: `${TYPES}\n${SIZE}\nexport function visit(node: Tree | undefined): void {
        use(size(node as Tree)); use(size(node!)); node?.children.forEach(visit); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\nfunction size(node: Tree): number {
        const first = node.children[0]; return first ? 1 + size(first) : 1; }
      declare class TreeVisitor {}
      export class Printer extends TreeVisitor { leave(node: Tree): void { use(size(node)); } }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\ndeclare class TreeVisitor {}
      export class Printer extends TreeVisitor { visitBinary(node: Tree): void { use(this.size(node)); }
        size(node: Tree): number { return node.children.reduce((sum, child) => sum + this.size(child), 1); } }`,
      errors: [{ messageId: 'walkPerNode', data: { helper: 'this.size' } }],
    },
    {
      code: `${TYPES}\n${SIZE}\nexport function visit(node: Tree): void {
        use(size(node)); ts.forEachChild(node, visit); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\nexport function fold(node: Tree): number {
        let total = size(node); for (const child of node.children) total += fold(child); return total; }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\nexport const rule = { create() { return {
        BinaryExpression(node: Tree) { use(size(node)); } }; } };`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\ndeclare function traverse(ast: Tree, visitor: object): void;
      export function run(ast: Tree): void {
        traverse(ast, { enter(path: { node: Tree }) { use(size(path.node)); } }); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\nconst size = (node: Tree): number => node.children.reduce((sum, child) => sum + size(child), 1);
      export function visit(node: Tree): void { use(size(node)); node.children.forEach(visit); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\nexport function visit(node: Tree): void {
        let depth = 0;
        for (let current = node.parent; current !== undefined; current = current.parent) depth += 1;
        use(depth); ts.forEachChild(node, visit); }`,
      errors: [CLIMB],
    },
    {
      code: `${TYPES}\nexport const rule = { create() { return {
        Identifier(node: Tree) { let current: Tree | undefined = node; let depth = 0;
          while (current) { depth += 1; current = current.parent; } use(depth); } }; } };`,
      errors: [CLIMB],
    },
    {
      code: `${TYPES}\ndeclare const tables: Record<string, (node: Tree) => void>;
      function size(node: Tree): number {
        tables[node.kind]?.(node); let total = 1;
        for (const child of node.children) total += size(child); return total; }
      export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\nexport const rule = { create: () => ({
        BinaryExpression(node: Tree) { use(size(node)); } }) };`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\nexport class Rule { create() { return {
        BinaryExpression(node: Tree) { use(size(node)); } }; } }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\n${SIZE}\ndeclare const ts2: { TreeVisitor: new () => object };
      export const Printer = class extends ts2.TreeVisitor { visitBinary(node: Tree): void { use(size(node)); } };`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\nfunction size(node: Tree): number {
        let total = 1; let child: Tree;
        for (child of node.children) total += size(child); return total; }
      export function visit(node: Tree): void { use(size(node)); ts.forEachChild(node, visit); }`,
      errors: [WALK],
    },
    {
      code: `${TYPES}\nexport function visit(node: Tree): void {
        let current: Tree | null | undefined = node;
        while (current != null) { current = current.parent; }
        let other: Tree | null | undefined = node;
        while (other !== null) { other = other.parent; }
        ts.forEachChild(node, visit); }`,
      errors: [CLIMB, CLIMB],
    },
  ],
});

tester.run('no-recursive-walk-per-visited-node: visitor classes', rule, {
  valid: [],
  invalid: [
    {
      code: `${TYPES}\n${SIZE}\nexport class Sizes implements TreeVisitor { visitNode(node: Tree): void { use(size(node)); } }`,
      errors: [WALK],
    },
  ],
});
