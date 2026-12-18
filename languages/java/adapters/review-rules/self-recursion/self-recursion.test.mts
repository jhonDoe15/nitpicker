import { describe, expect, it } from 'vitest';
import { PROJECT, useTempProjects } from '../test-support/temp-projects.mts';
import { readSelfRecursionFindings as read } from './self-recursion.mts';

const projectWith = useTempProjects('nitpicker-jvm-recursion-');

function java(body: string) {
  const root = projectWith({
    'src/main/java/shop/Walker.java': `package shop;\nclass Walker {\n${body}\n}\n`,
  });
  return read(root, { projects: [PROJECT], kotlin: false });
}

function kotlin(body: string) {
  const root = projectWith({
    'src/main/kotlin/shop/Walker.kt': `package shop\nclass Walker {\n${body}\n}\n`,
  });
  return read(root, { projects: [PROJECT], kotlin: true });
}

const TOTAL = `  int total(Node node) {
    if (node == null) { return 0; }
    return node.value + total(node.next);
  }`;

describe('SelfRecursion in Java', () => {
  it('reports a method that calls itself, on the call, naming the loop forms', () => {
    const [finding, ...rest] = java(TOTAL);

    expect(rest).toEqual([]);
    expect(finding?.location.line).toBe(5);
    expect(finding?.message).toBe(
      '`total` calls itself. Retry or poll: loop over attempt numbers. Tree walk (directories, AST, JSON): loop over a worklist, a `Deque` or `List` that each step adds the node\'s children to. Flat data: a stream with `map` or `flatMap`, or a loop. An exception fits only when the recursion is bounded and deliberate. If this is intended, add {"rule":"pmd/SelfRecursion","paths":["src/main/java/shop/Walker.java"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('reports a cycle between two methods once, on the method declared first', () => {
    const findings = java(`  boolean even(int n) { return n == 0 || odd(n - 1); }
  boolean odd(int n) { return n != 0 && even(n - 1); }`);

    expect(findings.map(({ location }) => location.line)).toEqual([3]);
    expect(findings[0]?.message.startsWith('`even` and `odd` call each other.')).toBe(true);
  });

  it('allows delegation to an overload declared without a body with a different argument type', () => {
    expect(
      java(
        '  native String read(int index); String read(String key) { return key.isEmpty() ? key : read(1); }',
      ),
    ).toEqual([]);
  });

  it.each([
    [
      'reports only the recursive overload when the signatures have equal arity',
      `  String read(String key) { return key.isEmpty() ? key : read(1); }
  String read(int depth) { return depth == 0 ? "" : read(depth); }`,
      [4],
    ],
    [
      'reports a package-qualified static call to its own class',
      `  static int parseFrom(int n) { return n == 0 ? 0 : shop.Walker.parseFrom(n - 1); }`,
      [3],
    ],
    [
      'keeps calls with string and boolean literals on their own overload',
      `  String read(String key) { return key.isEmpty() ? key : read(""); }
  String read(boolean flag) { return flag ? read(false) : ""; }`,
      [3, 4],
    ],
    [
      'distinguishes a nested static target from its enclosing wrapper',
      `  static int parseFrom(int n) { return Walker.Proto.parseFrom(n); }
  static class Proto {
    static int parseFrom(int n) { return n == 0 ? 0 : Walker.Proto.parseFrom(n - 1); }
  }`,
      [5],
    ],
    [
      'keeps reporting typed calls inside an anonymous class body',
      `  int size(Walker other) {
    return new Sizer(Walker.class) {
      int size(Walker inner) { return other.size(inner); }
    }.size(this);
  }`,
      [5],
    ],
    [
      'reports a class-qualified call despite a sibling with the same signature',
      `  static int parseFrom(int n) { return n == 0 ? 0 : Walker.parseFrom(n - 1); }
  static class Proto { static int parseFrom(int n) { return n; } }`,
      [3],
    ],
  ])('%s', (_name, body, lines) => {
    expect(java(body).map(({ location }) => location.line)).toEqual(lines);
  });

  it('leaves unresolved overloads ambiguous', () => {
    expect(
      java(`  String read(String key) { return key.isEmpty() ? key : read(convert(key)); }
  String read(int depth) { return ""; }`),
    ).toEqual([]);
  });

  it('allows a nested class to call a same-named static method of its enclosing class', () => {
    expect(
      java(`  static native int parseFrom(int n);
  static class Proto {
    static int parseFrom(int n) { return Walker.parseFrom(n); }
  }`),
    ).toEqual([]);
  });

  it('reports this.name(...)', () => {
    expect(java('  int f(int n) { if (n > 0) { return this.f(n - 1); } return 0; }')).toHaveLength(
      1,
    );
  });

  it('reports a receiver declared as the same class in the method', () => {
    expect(java('  int size(Walker other) { return other.size(null); }')).toHaveLength(1);
  });

  it.each([
    [
      'a worklist loop',
      '  int total(Node root) {\n    int sum = 0;\n    for (Node n : pending(root)) { sum += n.value; }\n    return sum;\n  }',
    ],
    [
      'an overload that delegates',
      '  int size(Node n) { return size(n, 0); }\n  int size(Node n, int depth) { return depth; }',
    ],
    ['a call on another receiver', '  void walk(Node n) { if (n != null) { n.child.walk(); } }'],
    ['a scheduled callback', '  void poll() { executor.schedule(() -> poll(), 1, SECONDS); }'],
    ['the unconditional case Error Prone reports', '  int f(int n) { return f(n + 1); }'],
    ['a call without a matching method', '  void run() { helper(1); }'],
    [
      'a delegator on a call result',
      '  Walker inner() { return this; }\n  void merge(Walker other) {}\n  int find(String id) { return inner().find(id); }',
    ],
    [
      'equals on getClass()',
      '  void merge(Walker other) {}\n  public boolean equals(Object o) { return o.getClass().equals(getClass()); }',
    ],
    ['a call on a cast', '  int size(Object o) { return ((Walker) o).size(o); }'],
    [
      'a receiver declared as the class in another class of the file',
      '  int find(Store store) { return store.find(store); }\n}\nclass Other {\n  Walker store;',
    ],
  ])('allows %s', (_name, body) => {
    expect(java(body)).toEqual([]);
  });
});

describe('SelfRecursion in Kotlin', () => {
  it('reports a function that calls itself and mutual recursion', () => {
    const own = kotlin(
      '  fun total(node: Node?): Int {\n    if (node == null) return 0\n    return node.value + total(node.next)\n  }',
    );
    const mutual = kotlin(
      '  fun even(n: Int): Boolean = n == 0 || odd(n - 1)\n  fun odd(n: Int): Boolean = n != 0 && even(n - 1)',
    );

    expect(own.map(({ location }) => location.line)).toEqual([5]);
    expect(own[0]?.message.includes('ArrayDeque')).toBe(true);
    expect(mutual.map(({ location }) => location.line)).toEqual([3]);
  });

  it('reports a walk through the children of the same class', () => {
    const walk = kotlin(
      '  val children: List<Walker> = listOf()\n  fun walk() {\n    children.forEach { it.walk() }\n  }',
    );

    expect(walk.map(({ location }) => location.line)).toEqual([5]);
  });

  it('allows a worklist loop and a delegating overload', () => {
    expect(
      kotlin(
        '  fun total(root: Node): Int {\n    val pending = ArrayDeque(listOf(root))\n    var sum = 0\n    while (pending.isNotEmpty()) { sum += pending.removeFirst().value }\n    return sum\n  }\n  fun size(n: Node) = size(n, 0)\n  fun size(n: Node, depth: Int) = depth',
      ),
    ).toEqual([]);
  });
});

describe('SelfRecursion receivers in Kotlin', () => {
  it.each([
    [
      'a lambda with a named parameter over the children',
      '  val children: List<Walker> = listOf()\n  fun walk() {\n    children.forEach { c -> c.walk() }\n  }',
      [5],
    ],
    [
      'a for loop over the children',
      '  val children: List<Walker> = listOf()\n  fun walk() {\n    for (child in children) child.walk()\n  }',
      [5],
    ],
    [
      'a call qualified by the class name',
      '  fun total(n: Int): Int = if (n == 0) 0 else Walker.total(n - 1)',
      [3],
    ],
    [
      'a call qualified by a longer path',
      '  fun total(n: Int): Int = if (n == 0) 0 else shop.Walker.total(n - 1)',
      [],
    ],
    [
      'a lambda over a collection of another class',
      '  val children: List<Node> = listOf()\n  fun walk() {\n    children.forEach { it.walk() }\n  }',
      [],
    ],
    [
      'a loop over a collection that is not declared',
      '  fun walk() {\n    for (child in missing) child.walk()\n  }',
      [],
    ],
    [
      'a call that two overloads of the same arity could take',
      '  fun put(key: String) { if (key.isEmpty()) put(key) }\n  fun put(key: Int) {}',
      [],
    ],
  ])('reports %s', (_name, body, lines) => {
    expect(kotlin(body).map(({ location }) => location.line)).toEqual(lines);
  });
});

describe('SelfRecursion overloads in Java', () => {
  it.each([
    [
      'a call with a literal of a type no overload takes',
      '  void put(String key, int n) { put("a", 1); }\n  void put(int key, String n) { put(1, "a"); }',
      [],
    ],
    [
      'a call that passes an untyped value to two overloads',
      '  void put(String key) { put(other); }\n  void put(int key) { }',
      [],
    ],
    [
      'a call that passes a parameter to the overload of its own type',
      '  void put(String key) { if (key.isEmpty()) { put(key); } }\n  void put(int key) { }',
      [3],
    ],
    [
      'a call with a number that is not an integer',
      '  void put(String key) { put(1.5); }\n  void put(int key) { }',
      [],
    ],
    [
      'a call with an unnamed argument expression',
      '  void put(String key) { put(key + 1); }\n  void put(int key) { }',
      [],
    ],
    [
      'a recursive call made twice from one method',
      '  int fib(int n) { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }',
      [3],
    ],
    [
      'a call to a name declared with another number of parameters',
      '  void run(int a, int b) { if (a > 0) { run(a); } }',
      [],
    ],
    [
      'a call that passes an array to overloads',
      '  void put(String[] key) { if (key == null) { put(key); } }\n  void put(int key) { }',
      [],
    ],
  ])('reports %s', (_name, body, lines) => {
    expect(java(body).map(({ location }) => location.line)).toEqual(lines);
  });
});
