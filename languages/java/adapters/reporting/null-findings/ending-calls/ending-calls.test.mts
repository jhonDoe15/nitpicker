import { describe, expect, it } from 'vitest';
import { textIndex } from '../../source-facts/source-index.mts';
import { endingCalls } from './ending-calls.mts';

const FILE = 'Ctl.java';

function endsAt(text: string, line: number, neverReturns: readonly string[] = []): boolean {
  return endingCalls(textIndex([{ file: FILE, text }]), neverReturns).endsIfAt(FILE, line);
}

function endsIn(
  files: Readonly<Record<string, string>>,
  [file, line]: readonly [string, number],
  neverReturns: readonly string[] = [],
): boolean {
  const texts = Object.entries(files).map(([name, text]) => ({ file: name, text }));
  return endingCalls(textIndex(texts), neverReturns).endsIfAt(file, line);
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
    [
      'a private helper reached through this',
      'this.stop();',
      'private void stop() { throw new Error(); }',
    ],
    ['a final helper', 'stop();', 'final void stop() { throw new Error(); }'],
    [
      'a helper that calls another helper',
      'outer();',
      'private void outer() { inner(); } private static void inner() { throw new Error(); }',
    ],
  ])('knows %s ends the branch', (_, statement, members) => {
    expect(endsAt(branch(statement, members), 5)).toBe(true);
  });

  it.each([
    ['a helper that calls itself', 'loop();', 'private void loop() { loop(); }'],
    [
      'a helper with a return',
      'stop();',
      'static void stop() { if (x) { return; } throw new Error(); }',
    ],
    ['an instance helper a subclass may override', 'stop();', 'void stop() { throw new Error(); }'],
    [
      'an instance helper with a final parameter',
      'stop("x");',
      'protected void stop(final String m) { throw new Error(m); }',
    ],
    [
      'a helper with an overload',
      'stop();',
      'static void stop() { throw new Error(); } static void stop(int code) { log(code); }',
    ],
    [
      'a helper also declared without a body',
      'stop(404);',
      'static void stop(String m) { throw new Error(m); } abstract void stop(int code);',
    ],
    [
      'a call with more arguments than the helper has parameters',
      'stop("a", "b");',
      'static void stop(String... parts) { throw new Error(); }',
    ],
    [
      'a call whose result is used further',
      'stop().run();',
      'Runnable stop() { throw new Error(); }',
    ],
    ['an assignment', 'value = make();', ''],
    ['a call on a value of unknown type', 'helper.stop();', ''],
    ['an unknown method', 'missing();', ''],
    ['an empty helper', 'stop();', 'static void stop() { }'],
  ])('does not take %s as an exit', (_, statement, members) => {
    expect(endsAt(branch(statement, members), 5)).toBe(false);
  });

  it('knows a lambda with a block body held in a local variable ends the branch', () => {
    const text = `class Ctl {
  void show(Object value) {
    Runnable halt = () -> { log(); stop(); };
    assert halt != null;
    if (value == null) { halt.run(); }
  }
  private static void stop() { throw new IllegalStateException(); }
}
`;
    expect(endsAt(text, 5)).toBe(true);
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
    ['has an expression body', 'Runnable halt = () -> stop();'],
    ['only logs', 'Runnable halt = () -> { log(); };'],
    ['is not a JDK functional interface', 'Check halt = () -> { throw new Error(); };'],
    ['is held in a var', 'var halt = (Runnable) () -> { throw new Error(); };'],
    [
      'shares its name with a catch parameter',
      'Runnable halt = () -> { throw new Error(); }; try { log(); } catch (Error halt) { }',
    ],
    [
      'shares its name with a lambda parameter',
      'Runnable halt = () -> { throw new Error(); }; items.forEach(halt -> log());',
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

  it.each([
    [
      'a field when a same-named lambda local is out of scope',
      `class Ctl {
  private Runnable halt = this::warn;
  void show(Object value) {
    if (init) { Runnable halt = () -> { throw new IllegalStateException(); }; register(halt); }
    if (value == null) { halt.run(); }
    value.toString();
  }
}
`,
    ],
    [
      'an enhanced-for variable named like an earlier block-scoped lambda',
      `class Ctl {
  void show(Object v, List<Runnable> handlers) {
    { Runnable halt = () -> { throw new IllegalStateException(); }; halt.run(); }
    for (Runnable halt : handlers) {
    if (v == null) { halt.run(); }
    v.toString(); }
  }
}
`,
    ],
    [
      'a method of the lambda value that does not run it',
      `class Ctl {
  void show(Object value) {
    Consumer<String> halt = s -> { throw new IllegalStateException(s); };
    log();
    if (value == null) { halt.andThen(log); }
  }
}
`,
    ],
  ])('keeps reporting a call on %s', (_, text) => {
    expect(endsAt(text, 5)).toBe(false);
  });

  it.each([
    ['a default method of a project functional interface', 'Check halt', 'halt.describe();'],
    ['a method Object declares', 'Runnable halt', 'halt.notifyAll();'],
    [
      'the abstract method of a Consumer it cannot resolve',
      'Consumer<String> halt',
      'halt.accept("x");',
    ],
    ['a Runnable that names a project class', 'Runnable halt', 'halt.run();', 'class Runnable { }'],
  ])('keeps reporting a lambda local called through %s', (_, declared, call, extra = '') => {
    const text = `package demo;
class Ctl {
  void show(Object value) {
    ${declared} = s -> { throw new IllegalStateException(); };
    if (value == null) { ${call} }
  }
}
${extra}
`;
    expect(endsAt(text, 5)).toBe(false);
  });

  it.each([
    ['import java.util.function.Consumer;', 'Consumer<String>'],
    ['import java.util.function.*;', 'BiConsumer<String, Integer>'],
    ['', 'java.util.function.Consumer<String>'],
  ])('runs a JDK functional interface lambda through %s %s', (imports, declared) => {
    const text = `package demo;
${imports}
class Ctl {
  void show(Object value) {
    ${declared} halt = (a) -> { throw new IllegalStateException(); };
    if (value == null) { halt.accept("x"); }
  }
}
`;
    expect(endsAt(text, 6)).toBe(true);
  });

  it('picks the guard a finding names when one line holds two', () => {
    const text = `class Ctl {
  private static void fail(String m) { throw new IllegalStateException(m); }
  void show(Draft draft, Order order) {
    if (draft == null) { fail("draft"); } if (order == null) { log("no order"); }
    order.ship();
  }
}
`;
    const ending = endingCalls(textIndex([{ file: FILE, text }]), []);
    expect(ending.endsIfAt(FILE, 4, 'order')).toBe(false);
    expect(ending.endsIfAt(FILE, 4, 'draft')).toBe(true);
    expect(ending.endsIfAt(FILE, 4)).toBe(false);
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

  it.each([
    ['a nested class', 'static class Part', true],
    // A library superclass may declare the name itself, so even a configured outer helper is unknown.
    [
      'a nested class whose superclass is outside the sources',
      'static class Job extends lib.Task',
      false,
    ],
  ])('keeps reporting a helper of the enclosing class called from %s', (_, header, configured) => {
    const text = `class Ctl {
  static void stop() { throw new IllegalStateException(); }
  ${header} {
    void show(Object value) {
      if (value == null) { stop(); }
    }
  }
}
`;
    expect(endsAt(text, 5)).toBe(false);
    expect(endsAt(text, 5, ['Ctl.stop'])).toBe(configured);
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

  describe('java.neverReturns for project classes and nested classes', () => {
    const responses = {
      'com/example/web/Responses.java': `package com.example.web;
public class Responses { public static void fail(String m) { Errors.raise(m); } }
`,
    };
    const caller = `package shop;
import com.example.web.Responses;
class Ctl {
  void show(Object value) {
    if (value == null) { Responses.fail("x"); }
  }
}
`;

    it('lets a configured entry win over the body of a project method', () => {
      const files = { ...responses, 'shop/Ctl.java': caller };
      expect(endsIn(files, ['shop/Ctl.java', 5], ['com.example.web.Responses.fail'])).toBe(true);
      expect(endsIn(files, ['shop/Ctl.java', 5])).toBe(false);
    });

    it.each([
      ['import com.example.Web.Responses;', 'Responses', 'com.example.Web$Responses.fail'],
      ['import com.example.Web;', 'Web.Responses', 'com.example.Web$Responses.fail'],
      ['import com.example.Web;', 'Web.Responses', 'com.example.Web.Responses.fail'],
    ])('matches a nested class: %s %s.fail with %s', (imports, receiver, entry) => {
      const text = `package shop;
${imports}
class Ctl {
  void show(Object value) {
    if (value == null) { ${receiver}.fail("x"); }
  }
}
`;
      expect(endsAt(text, 5, [entry])).toBe(true);
    });
  });

  describe('Play 1 evidence', () => {
    const controller = (header: string, extra = '') => `package web;
import play.mvc.*;
public class Orders extends Controller {
  ${extra}
  ${header} {
    if (find(id) == null) { notFound("missing"); }
  }
}
`;

    it('takes a Play render call as an exit in a static void action', () => {
      const ending = endingCalls(
        textIndex([{ file: FILE, text: controller('public static void show(long id)') }]),
        [],
      );
      expect(ending.endsIfAt(FILE, 6)).toBe(true);
      expect(ending.endsIfAt(FILE, 6)).toBe(true);
    });

    it('takes renderJSON as a Play 1 method and a name Play 1 lacks as an unknown one', () => {
      const action = controller('public static void show(long id)');
      expect(endsAt(action.replace('notFound', 'renderJSON'), 6)).toBe(true);
      expect(endsAt(action.replace('notFound', 'renderPanel'), 6)).toBe(false);
    });

    it('keeps reporting when another source of the project uses the Play 2 API', () => {
      const base = `package controllers;
import play.mvc.Controller;
abstract class BaseCtl extends Controller {
  static void audit(Order o) {
    if (o == null) { badRequest("none"); }
    log(o.id);
  }
}
`;
      const play2 = (imports: string) => `package controllers;
${imports}
public class Orders extends BaseCtl { public static Result show() { return ok(); } }
`;
      const at = ['controllers/BaseCtl.java', 5] as const;
      expect(endsIn({ 'controllers/BaseCtl.java': base }, at)).toBe(true);
      for (const imports of ['import play.mvc.*;', 'import play.mvc.Result;']) {
        const files = {
          'controllers/BaseCtl.java': base,
          'controllers/Orders.java': play2(imports),
        };
        expect(endsIn(files, at)).toBe(false);
      }
    });

    it.each([
      ['an asynchronous Play 2 action', 'public CompletionStage<Result> show(long id)', ''],
      ['a Play 2.0 static action returning Result', 'public static Result show(long id)', ''],
      ['an instance method', 'public void show(long id)', ''],
      [
        'a static void method of a class with Play 2 actions',
        'static void show(long id)',
        'public CompletionStage<Result> list() { return null; }',
      ],
    ])('keeps reporting a discarded notFound() in %s', (_, header, extra) => {
      expect(endsAt(controller(header, extra), 6)).toBe(false);
    });

    it('needs a method around the call', () => {
      const text = `package web;
import play.mvc.Controller;
class Orders extends Controller {
  static { if (find(1) == null) { notFound("missing"); } }
}
`;
      expect(endsAt(text, 4)).toBe(false);
    });
  });

  it('reads no source until a branch is asked about, and others only when a name needs them', () => {
    const read: string[] = [];
    const entry = (file: string, text: string) => ({
      file,
      get text() {
        read.push(file);
        return text;
      },
    });
    const index = textIndex([
      entry(FILE, branch('stop();', 'static void stop() { throw new Error(); }')),
      entry('Other.java', 'class Other { }\n'),
    ]);
    const ending = endingCalls(index, []);

    expect(read).toEqual([]);
    expect(ending.endsIfAt(FILE, 4)).toBe(false);
    expect(read).toEqual([FILE]);
    expect(ending.endsIfAt(FILE, 5)).toBe(true);
    expect(read).toEqual([FILE]);
    expect(ending.endsIfAt(FILE, 5)).toBe(true);
    const other = entry(
      'Other.java',
      'class Other { static void stop() { throw new Error(); } }\n',
    );
    const both = textIndex([entry('Q.java', branch('Other.stop();')), other]);
    expect(endingCalls(both, []).endsIfAt('Q.java', 5)).toBe(true);
    expect(read).toEqual([FILE, 'Q.java', 'Other.java']);
  });
});
