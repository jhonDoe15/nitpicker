import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unguarded-recursion-entry.mts';

const tester = typescriptRuleTester();

const SHAPES =
  'function shapes(node) { return node.args.map((arg) => (arg.kind === "call" ? resolveCall(arg) : resolveConstructor(arg))); }\n';
const GUARDED_CALL =
  'const inProgress = new Set();\nexport function resolveCall(call) { if (!inProgress.add(call)) return undefined; try { return pick(call, shapes(call)); } finally { inProgress.delete(call); } }\n';

tester.run('no-unguarded-recursion-entry', rule, {
  valid: [
    `const seen = new Set<string>(); function relation(n) { if (n.cmp) return comparison(n); if (seen.has(n.id)) return 0; seen.add(n.id); return walk(n); } function comparison(n) { return walk(n.left); } function walk(n) { return relation(n.left) || relation(n.right); }`,
    `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { if (!inProgress.add(created)) return undefined; try { return pick(created, shapes(created)); } finally { inProgress.delete(created); } }`,
    `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { return resolveCall(created); }`,
    `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { return pick(created, []); }`,
    `const seen = new Set(); function relation(n) { if (seen.has(n)) return 0; seen.add(n); return comparison(n) || walk(n); } const comparison = (n) => walk(n.left); function walk(n) { return relation(n.left); }`,
    `${SHAPES}const inProgress = [];\nexport function resolveCall(call) { return pick(call, shapes(call)); }\nexport function resolveConstructor(created) { return pick(created, shapes(created)); }`,
    `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { return lonely(created); }\nfunction lonely(x) { return x; }`,
    `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { return resolveConstructor(created.next); }`,
  ],
  invalid: [
    {
      code: `const seen = new Set<string>(); function relation(n) { if (seen.has(n.id)) return 0; seen.add(n.id); return helper(n) || walk(n); } function helper(n) { return helper(n.left) || walk(n); } function walk(n) { return relation(n.left) || relation(n.right); }`,
      errors: [{ messageId: 'unguardedEntry' }],
    },
    {
      code: `const seen = new Set<string>(); function checked(n) { if (seen.has(n.id)) return 0; seen.add(n.id); return step(n); } function open(n) { return step(n.left); } function step(n) { return checked(n.left) || open(n.right); }`,
      errors: [{ messageId: 'unguardedEntry' }],
    },
    {
      code: `${SHAPES}${GUARDED_CALL}export function resolveConstructor(created) { return pick(created, shapes(created)); }`,
      errors: [{ messageId: 'unguardedEntry' as const }],
    },
    {
      code: 'export class Resolver { private readonly turns = new Map(); call(node) { if ((this.turns.get(node) ?? 0) > 2) return undefined; this.turns.set(node, (this.turns.get(node) ?? 0) + 1); return this.args(node); } create(node) { return this.args(node); } args(node) { return node.args.map((arg) => (arg.isNew ? this.create(arg) : this.call(arg))); } }',
      errors: [{ messageId: 'unguardedEntry' as const }],
    },
  ],
});
