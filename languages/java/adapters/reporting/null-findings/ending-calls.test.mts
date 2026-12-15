import { describe, expect, it } from 'vitest';
import { textIndex } from '../source-facts/source-index.mts';
import { endingCalls } from './ending-calls.mts';

const FILE = 'Ctl.java';

function endsAt(text: string, line: number, neverReturns: readonly string[] = []): boolean {
  return endingCalls(textIndex([{ file: FILE, text }]), neverReturns).endsIfAt(FILE, line);
}

function branch(statement: string, members = '', header = 'package demo;'): string {
  return `${header}
class Ctl {
  ${members}
  void show(Object value) {
    if (value == null) { ${statement} }
  }
}
`;
}

describe('endingCalls', () => {
  it.each([
    [
      'a helper that throws',
      'stop();',
      'static void stop() { throw new IllegalStateException(); }',
    ],
    ['a helper reached through this', 'this.stop();', 'void stop() { throw new Error(); }'],
    [
      'a helper that calls another helper',
      'outer();',
      'void outer() { inner(); } void inner() { throw new Error(); }',
    ],
  ])('knows %s ends the branch', (_, statement, members) => {
    expect(endsAt(branch(statement, members), 5)).toBe(true);
  });

  it.each([
    ['a helper that calls itself', 'loop();', 'void loop() { loop(); }'],
    ['a helper with a return', 'stop();', 'void stop() { if (x) { return; } throw new Error(); }'],
    [
      'a call whose result is used further',
      'stop().run();',
      'Runnable stop() { throw new Error(); }',
    ],
    ['an assignment', 'value = make();', ''],
    ['a call on a value of unknown type', 'helper.stop();', ''],
    ['an unknown method', 'missing();', ''],
    ['an empty helper', 'stop();', 'void stop() { }'],
  ])('does not take %s as an exit', (_, statement, members) => {
    expect(endsAt(branch(statement, members), 5)).toBe(false);
  });

  it('knows a lambda with a block body held in a local variable ends the branch', () => {
    const text = `class Ctl {
  void show(Object value) {
    Runnable halt = () -> { log(); throw new IllegalStateException(); };
    if (value == null) { halt.run(); }
  }
}
`;
    expect(endsAt(text, 4)).toBe(true);
  });

  it.each([
    [
      'returns early on some path',
      'Runnable halt = () -> { if (lenient) { log(); return; } throw new IllegalStateException(); };',
    ],
    [
      'is reassigned to a method reference',
      'Runnable halt = () -> { throw new IllegalStateException(); }; if (lenient) { halt = this::warn; }',
    ],
    [
      'is reassigned to another variable',
      'Runnable halt = () -> { throw new IllegalStateException(); }; if (lenient) { halt = quiet; }',
    ],
  ])('does not take a lambda in a local as an exit when it %s', (_, declaration) => {
    const text = `class Ctl {
  void show(Object value) {
    ${declaration}
    if (value == null) { halt.run(); }
  }
}
`;
    expect(endsAt(text, 4)).toBe(false);
  });

  it('resolves a configured class through a wildcard import or the default package', () => {
    const wildcard = branch('Halt.stop();', '', 'package demo;\nimport demo.web.*;');
    const bare = branch('Halt.stop();', '', '');

    expect(endsAt(wildcard, 6, ['demo.web.Halt.stop'])).toBe(true);
    expect(endsAt(bare, 5, ['Halt.stop'])).toBe(true);
  });

  it('answers no for a line without an if and for a file it does not know', () => {
    const text = branch('stop();', 'static void stop() { throw new Error(); }');
    const ending = endingCalls(textIndex([{ file: FILE, text }]), []);

    expect(ending.endsIfAt(FILE, 4)).toBe(false);
    expect(ending.endsIfAt('Other.java', 5)).toBe(false);
  });

  it('finds a helper of the enclosing class from a nested class', () => {
    const text = `class Ctl {
  static void stop() { throw new IllegalStateException(); }
  static class Part {
    void show(Object value) {
      if (value == null) { stop(); }
    }
  }
}
`;
    expect(endsAt(text, 5)).toBe(true);
  });

  it('reads an if without braces', () => {
    const text = `class Ctl {
  static void stop() { throw new IllegalStateException(); }
  void show(Object value) {
    if (value == null) stop();
  }
}
`;
    expect(endsAt(text, 4)).toBe(true);
  });

  it('looks for no lambda outside a method body', () => {
    const text = `class Ctl {
  static {
    if (VALUE == null) { helper.stop(); }
  }
}
`;
    expect(endsAt(text, 3)).toBe(false);
  });

  it('skips a listed file it cannot read', () => {
    const text = branch('stop();', 'static void stop() { throw new Error(); }');
    const known = textIndex([{ file: FILE, text }]);
    const index = { files: () => ['Gone.java', FILE], source: known.source };

    expect(endingCalls(index, []).endsIfAt(FILE, 5)).toBe(true);
  });

  it('stops at a cycle of superclasses', () => {
    const text = `class A extends B { void show(Object v) { if (v == null) { stop(); } } }
class B extends A { }
`;
    expect(endsAt(text, 1)).toBe(false);
  });
});
