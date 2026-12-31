import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../../test-support/temp-projects.mts';
import { readSelfRecursionFindings } from '../self-recursion.mts';

const projectWith = useTempProjects('nitpicker-jvm-bounded-');

function java(body: string): number {
  const root = projectWith({
    'src/main/java/shop/Walker.java': `package shop;\nclass Walker {\n  private static final int DEEPEST = 5;\n  static int mutable = 5;\n${body}\n}\n`,
  });
  return readSelfRecursionFindings(root, { projects: [PROJECT], kotlin: false }).length;
}

function kotlin(body: string): number {
  const root = projectWith({
    'src/main/kotlin/shop/Walker.kt': `package shop\nprivate const val DEEPEST = 5\nprivate val TYPED: Int = 5\nprivate var mutable = 5\n${body}\n`,
  });
  return readSelfRecursionFindings(root, { projects: [PROJECT], kotlin: true }).length;
}

describe('SelfRecursion that stops at a fixed depth in Java', () => {
  it.each([
    [
      'leaves past the limit',
      'if (depth > DEEPEST) { log(node); return 0; }\nreturn f(node.next(), depth + 1);',
    ],
    [
      'leaves without braces',
      'if (node == null || 5 <= depth) return 0;\nreturn f(node.next(), 1 + depth);',
    ],
    [
      'throws past the limit',
      'if (depth >= 5) throw new Deep();\nfor (Node child : node.children()) { total += f(child, depth + 1); }\nreturn total;',
    ],
    [
      'runs below the limit',
      'if (node != null && depth < DEEPEST) { return f(node.next(), depth + 1); }\nreturn 0;',
    ],
    [
      'runs in the else',
      'if (depth > 5) { log(node); } else if (node.ok()) { return f(node, depth + 1); }\nreturn 0;',
    ],
    ['is an operand', 'return depth < 5 && f(node, depth + 1);'],
    ['is an operand of a negation', 'return !(depth < 5) || (node.ok() && f(node, depth + 1));'],
    ['is one arm', 'return node == null ? 0 : depth > DEEPEST ? 1 : f(node.next(), depth + 1);'],
    ['is the first arm', 'return depth < DEEPEST ? f(node.next(), depth + 1) : 0;'],
    ['only at the first depth', 'if (depth == 0) return f(node, depth + 1);\nreturn 0;'],
    [
      'in one case',
      'switch (node.kind()) {\n case 1: if (depth > 5) break; return f(node, depth + 1);\n default: return 0;\n}',
    ],
  ])('is not reported when it %s', (_, body) => {
    expect(java(`  int f(Node node, int depth) {\n${body}\n}`)).toBe(0);
  });

  it.each([
    ['hands the depth on as it was', 'if (depth > 5) return 0;\nreturn f(node.next(), depth);'],
    ['never compares', 'if (node == null) return 0;\nreturn f(node.next(), depth + 1);'],
    [
      'sets the depth back',
      'if (depth > 5) return 0;\ndepth = 0;\nreturn f(node.next(), depth + 1);',
    ],
    ['goes on past the limit', 'if (depth > 5) { log(node); }\nreturn f(node.next(), depth + 1);'],
    [
      'stops for some',
      'if (depth > 5 && node.ok()) { return 0; }\nreturn f(node.next(), depth + 1);',
    ],
    [
      'stops below another condition',
      'if (node.ok()) if (depth > 5) return 0;\nreturn f(node.next(), depth + 1);',
    ],
    [
      'stops in another block',
      'if (node.ok()) { if (depth > 5) { return 0; } }\nreturn f(node.next(), depth + 1);',
    ],
    [
      'stops in another case',
      'switch (node.kind()) {\n case 1: if (depth > 5) return 0;\n case 2: return f(node, depth + 1);\n default: return 0;\n}',
    ],
    [
      'has a limit that changes',
      'if (depth > mutable) return 0;\nreturn f(node.next(), depth + 1);',
    ],
    [
      'has a limit past the stack',
      'if (depth > 1_000_000) return 0;\nreturn f(node.next(), depth + 1);',
    ],
    ['runs past the limit', 'if (depth > 5) { return f(node.next(), depth + 1); }\nreturn 0;'],
    [
      'adds something unknown',
      'if (depth > 5) return 0;\nreturn f(node.next(), depth + node.size());',
    ],
    ['masks the depth', 'if (depth > 5) return 0;\ndepth &= 0;\nreturn f(node, depth + 1);'],
    ['shifts the depth', 'if (depth > 5) return 0;\ndepth >>= 3;\nreturn f(node, depth + 1);'],
    [
      'hides the depth in a lambda',
      'if (depth > 5) return 0;\nreturn node.map((depth, child) -> f(child, depth + 1));',
    ],
    ['only leaves a label', 'a: if (depth > 5) break a;\nreturn f(node.next(), depth + 1);'],
    [
      'only leaves a loop',
      'do if (depth > 5) break; while (node.ok());\nreturn f(node.next(), depth + 1);',
    ],
    ['adds nothing', 'if (depth > 5) return 0;\nreturn f(node.next(), depth + 0);'],
    [
      'stops at the limit or for another reason',
      'if (depth < 5 || node.ok()) { return f(node.next(), depth + 1); }\nreturn 0;',
    ],
    [
      'loops past the limit',
      'if (depth > 5) for (Node child : node.children()) log(child);\nreturn f(node.next(), depth + 1);',
    ],
    ['does nothing past the limit', 'if (depth > 5) {}\nreturn f(node.next(), depth + 1);'],
    ['is asked with an or', 'return depth < 5 || f(node.next(), depth + 1);'],
    ['is another arm', 'return depth < 5 ? 0 : f(node.next(), depth + 1);'],
    [
      'compares earlier',
      'boolean low = depth < 5 && node.ok();\nreturn f(node.next(), depth + 1);',
    ],
  ])('is reported when it %s', (_, body) => {
    expect(java(`  int f(Node node, int depth) {\n${body}\n}`)).toBe(1);
  });

  it('follows the depth through the other methods of a cycle', () => {
    const cycle = (
      limit: string,
    ) => `  int first(Node node, int depth) { ${limit} return second(depth, node); }
  int second(int level, Node node) { return node.ok() ? first(node.next(), level + 1) : 0; }`;

    expect(java(cycle('if (depth > DEEPEST) return 0;'))).toBe(0);
    expect(java(cycle(''))).toBe(1);
  });

  it('reports a cycle in which a method gets the depth and another number', () => {
    expect(
      java(`  int first(Node node, int depth, int other) {
    if (depth > DEEPEST) return 0;
    return second(depth, node) + second(other, node);
  }
  int second(int level, Node node) { return first(node.next(), level + 1, 0); }`),
    ).toBe(1);
  });

  it.each([
    ['drops the depth', 'return first(node, 0);'],
    ['hands on another number', 'return first(node, node.size());'],
  ])('reports a cycle in which a method %s', (_, body) => {
    expect(
      java(`  int first(Node node, int depth) { if (depth > DEEPEST) return 0; return second(node); }
  int second(Node node) { ${body} }`),
    ).toBe(1);
  });

  it.each([
    ['a parameter', '', ', int most'],
    ['a parameter with the name of a field', 'private final int most = 5;', ', int most'],
    ['a constant of another method', 'void g() { final int most = 5; }', ''],
  ])('reports a limit that is %s', (_, member, parameter) => {
    const given = parameter === '' ? '' : ', most';
    expect(
      java(
        `  ${member}\n  int f(Node node, int depth${parameter}) { if (depth > most) return 0; return f(node.next(), depth + 1${given}); }`,
      ),
    ).toBe(1);
  });

  it('counts whole numbers only', () => {
    expect(java('  int f(double depth) { if (depth > 5) return 0; return f(depth + 1); }')).toBe(1);
  });
});

describe('SelfRecursion that stops at a fixed depth in Kotlin', () => {
  it.each([
    [
      'leaves past the limit',
      '{\nif (depth > DEEPEST) return 0\nreturn f(node.next(), depth + 1)\n}',
    ],
    ['is an expression', '= if (depth >= TYPED) 0 else f(node.next(), depth + 1)'],
    [
      'names its arguments',
      '{\nif (depth > DEEPEST) {\nlog(node)\nreturn 0\n}\nreturn f(depth = depth + 1, node = node)\n}',
    ],
    ['is an operand on the next line', '=\ndepth < DEEPEST\n&& f(node.next(), depth + 1)'],
  ])('is not reported when it %s', (_, body) => {
    expect(kotlin(`fun f(node: Node, depth: Int): Int ${body}`)).toBe(0);
  });

  it.each([
    [
      'compares on the line before',
      '{\nval low = depth < DEEPEST && node.ok()\nf(node.next(), depth + 1)\nreturn 0\n}',
    ],
    [
      'has a limit that changes',
      '{\nif (depth > mutable) return 0\nreturn f(node.next(), depth + 1)\n}',
    ],
    [
      'hides the depth',
      '{\nif (depth > DEEPEST) return 0\nreturn node.map { depth -> f(node, depth + 1) }\n}',
    ],
    [
      'loops over other depths',
      '{\nif (depth > DEEPEST) return 0\nfor (depth in node.all) f(node, depth + 1)\nreturn 0\n}',
    ],
    [
      'takes a pair apart',
      '{\nif (depth > DEEPEST) return 0\nval (depth, child) = node.pair\nreturn f(child, depth + 1)\n}',
    ],
    [
      'declares the depth again',
      '{\nif (depth > DEEPEST) return 0\nval depth: Int = node.size\nreturn f(node, depth + 1)\n}',
    ],
    [
      'hides the depth beside another name',
      '{\nif (depth > DEEPEST) return 0\nreturn node.map { depth, child -> f(child, depth + 1) }\n}',
    ],
    [
      'has a limit that is worked out',
      '{\nval most by lazy { 9999 }\nif (depth > most) return 0\nreturn f(node, depth + 1)\n}',
    ],
    [
      'leaves for another condition',
      '{\nif (depth > DEEPEST)\nlog(node)\nreturn f(node.next(), depth + 1)\n}',
    ],
  ])('is reported when it %s', (_, body) => {
    expect(kotlin(`fun f(node: Node, depth: Int): Int ${body}`)).toBe(1);
  });

  it.each([
    [
      'at once',
      'fun f(node: Node, depth: Int = 0): Int {\nif (depth > 5) return 0\nf(node.left, depth + 1)\nreturn f(node.right)\n}',
      1,
    ],
    [
      'through another function',
      'fun f(node: Node, depth: Int = 0): Int {\nif (depth > 5) return 0\nreturn f(node, depth + 1) + g(node)\n}\nfun g(node: Node): Int = f(node)',
      1,
    ],
    [
      'never',
      'fun f(node: Node, depth: Int = 0): Int {\nif (depth > 5) return 0\nreturn f(node, depth + 1)\n}\nfun g(node: Node): Int = f(node)',
      0,
    ],
  ])('follows a default depth that a call starts again with %s', (_, code, count) => {
    expect(kotlin(code)).toBe(count);
  });
});
