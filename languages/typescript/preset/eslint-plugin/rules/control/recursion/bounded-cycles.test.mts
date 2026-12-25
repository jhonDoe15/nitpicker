import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-self-recursion.mts';

function recursive(code: string, ...names: readonly string[]) {
  return {
    code,
    errors: names.map((name) => ({ messageId: 'recursion' as const, data: { name } })),
  };
}

typescriptRuleTester().run('no-self-recursion at a fixed depth', rule, {
  valid: cases([
    'const DEEPEST = 5;\nfunction walk(node, depth) { if (depth > DEEPEST || !node) { return 0; } return walk(node.next, depth + 1); }',
    'const walk = (node, depth = 0) => node && depth < 5 ? walk(node.next, 1 + depth) : 0;',
    'function walk(node, depth) { return !(depth >= 5) && walk(node, depth + 1); }',
    'function walk(node, depth) { return 5 < depth || walk(node, depth + 1); }',
    'function walk(node, depth) { if (depth === 0) { walk(node, depth + 1); } }',
    'function walk(node, depth) { if (depth >= 5) { node.stop(); } else { walk(node, depth + 1); } }',
    'function walk(node, depth) { switch (node.kind) { case 1: if (depth !== 0) throw new Error("deep"); walk(node, depth + 2); } }',
    'function first(node, depth) { return depth > 5 ? 0 : second(depth, node); }\nfunction second(level, node) { return first(node, level + 1); }',
  ]),
  invalid: [
    recursive(
      'function walk(node, depth) { if (depth > 5) return; walk(...node.next, depth + 1); }',
      'walk',
    ),
    recursive(
      'function walk(node, depth) { if (depth > 5) return; node.children.forEach(walk); }',
      'walk',
    ),
    recursive('function walk(depth) { if (walk(depth + 1)) { return depth > 5; } }', 'walk'),
    recursive('function walk(depth) { return depth > 5 ? 0 : walk(depth + 0); }', 'walk'),
    recursive('function walk(node, depth) { return depth > 5 ? 0 : walk(node, depth); }', 'walk'),
    recursive('function walk(node, depth) { return node ? 0 : walk(node, depth + 1); }', 'walk'),
    recursive(
      'function walk(depth) { if (depth > 5) return; depth = 0; walk(depth + 1); }',
      'walk',
    ),
    recursive('function walk(depth) { if (depth > 5) { log(); } walk(depth + 1); }', 'walk'),
    recursive(
      'function walk(a, depth) { if (depth > 5 && a) return; walk(a, depth + 1); }',
      'walk',
    ),
    recursive('function walk(depth) { return depth > 1000000 ? 0 : walk(depth + 1); }', 'walk'),
    recursive(
      'function walk(depth, most) { return depth > most ? 0 : walk(depth + 1, most); }',
      'walk',
    ),
    recursive('function walk(depth) { return walk(depth + 1) > 0 || depth > 5; }', 'walk'),
    recursive('function walk(depth) { return depth > 5 ? walk(depth + 1) : 0; }', 'walk'),
    recursive('function walk(depth, by) { return depth > 5 ? 0 : walk(depth + by); }', 'walk'),
    recursive('function walk(...rest) { return rest[1] > 5 ? 0 : walk(...rest); }', 'walk'),
    recursive(
      'function walk({ depth }) { return depth > 5 ? 0 : walk({ depth: depth + 1 }); }',
      'walk',
    ),
    recursive('function walk(depth) { return depth > 5 ?? walk(depth + 1); }', 'walk'),
    {
      code: 'function low(depth) { return depth > 5 ? 0 : up(depth + 1); }\nfunction up(depth) { return go ? up(depth + 1) : low(depth); }',
      errors: [
        { messageId: 'mutualRecursion' as const, data: { name: 'low', other: 'up' } },
        { messageId: 'recursion' as const, data: { name: 'up' } },
      ],
    },
  ],
});
