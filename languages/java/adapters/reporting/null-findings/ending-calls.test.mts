import { describe, expect, it } from 'vitest';
import { textIndex } from '../source-facts/source-index.mts';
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

  describe('class names', () => {
    const helper = (pkg: string, body: string) => `package ${pkg};
public class Helper { protected static void fail(String m) { ${body} } }
`;
    const helpers = {
      'a/Helper.java': helper('a', 'System.out.println(m);'),
      'b/Helper.java': helper('b', 'throw new RuntimeException(m);'),
    };
    const caller = (imports: string) => `package c;
${imports}
class Ctl extends Helper {
  void show(Object value) {
    if (value == null) { fail("x"); }
  }
}
`;

    it('resolves a superclass through the imports, not by its simple name alone', () => {
      expect(
        endsIn({ ...helpers, 'c/Ctl.java': caller('import a.Helper;') }, ['c/Ctl.java', 5]),
      ).toBe(false);
      expect(
        endsIn({ ...helpers, 'c/Ctl.java': caller('import b.Helper;') }, ['c/Ctl.java', 5]),
      ).toBe(true);
    });

    it('keeps reporting when two wildcard imports offer the superclass', () => {
      const files = { ...helpers, 'c/Ctl.java': caller('import a.*;\nimport b.*;') };
      expect(endsIn(files, ['c/Ctl.java', 6])).toBe(false);
      expect(endsIn({ ...helpers, 'c/Ctl.java': caller('import b.*;') }, ['c/Ctl.java', 5])).toBe(
        true,
      );
    });

    it('keeps reporting when two source files declare the same class', () => {
      const files = {
        'a/Helper.java': helper('a', 'System.out.println(m);'),
        'copy/a/Helper.java': helper('a', 'throw new RuntimeException(m);'),
        'c/Ctl.java': caller('import a.Helper;'),
      };
      expect(endsIn(files, ['c/Ctl.java', 5])).toBe(false);
    });

    it('takes the superclass after a type parameter bound', () => {
      const text = `package web;
import play.mvc.Controller;
public class Api<T extends Model> extends Controller {
  public static void show(long id) {
    if (find(id) == null) { notFound("missing"); }
  }
}
`;
      expect(endsAt(text, 5)).toBe(true);
    });

    it('follows a project class named like the framework class it extends', () => {
      const files = {
        'web/Controller.java':
          'package web;\npublic class Controller extends play.mvc.Controller { }\n',
        'web/Orders.java': `package web;
class Orders extends Controller {
  static void show(long id) {
    if (find(id) == null) { notFound("missing"); }
  }
}
`,
      };
      expect(endsIn(files, ['web/Orders.java', 4])).toBe(true);
    });

    it('resolves a class name from a class nested two levels deep', () => {
      const text = `class Ctl {
  static void stop() { throw new IllegalStateException(); }
  static class Outer {
    static class Inner {
      void show(Object value) {
        if (value == null) { Ctl.stop(); }
      }
    }
  }
}
`;
      expect(endsAt(text, 6)).toBe(true);
    });

    it('looks up no class for a call made outside a class it knows', () => {
      const text = `enum Mode {
  ON;
  void show(Object value) {
    if (value == null) { Halt.stop(); }
  }
}
`;
      expect(endsAt(text, 4, ['Halt.stop'])).toBe(false);
    });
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

  describe('virtual calls and super', () => {
    const base = (method: string) => `package shop;
class Base {
  ${method}
  void show(Object value) {
    if (value == null) { onMissing(); }
  }
}
`;
    const sub = (body: string) =>
      `package shop;\nclass Lenient extends Base { @Override protected void onMissing() { ${body} } }\n`;
    const throwing = 'protected void onMissing() { throw new IllegalStateException(); }';

    it('keeps reporting when a project subclass overrides the helper with one that returns', () => {
      const files = { 'shop/Base.java': base(throwing), 'shop/Lenient.java': sub('log();') };
      expect(endsIn(files, ['shop/Base.java', 5])).toBe(false);
    });

    it('keeps reporting when a subclass whose superclass is ambiguous declares the helper', () => {
      const other = 'package other;\npublic class Base { }\n';
      const lenient = `package shop;
import other.*;
import more.*;
class Lenient extends Base { protected void onMissing() { log(); } }
`;
      const files = {
        'shop/Base.java': base(throwing),
        'other/Base.java': other,
        'more/Base.java': 'package more;\npublic class Base { }\n',
        'shop/Lenient.java': lenient,
      };
      expect(endsIn(files, ['shop/Base.java', 5])).toBe(false);
    });

    it.each([
      ['every override also throws', throwing, sub('throw new IllegalArgumentException();')],
      ['the helper is final', 'protected final void onMissing() { throw new Error(); }', ''],
    ])('takes the call as an exit when %s', (_, method, lenient) => {
      const files = { 'shop/Base.java': base(method), 'shop/Lenient.java': lenient };
      expect(endsIn(files, ['shop/Base.java', 5])).toBe(true);
    });

    const superCall = (parent: string, own: string, call = 'super.fail("x");') => ({
      'shop/Base.java': `package shop;\nclass Base { ${parent} }\n`,
      'shop/Ctl.java': `package shop;
class Ctl extends Base {
  ${own}
  void show(Object value) {
    if (value == null) { ${call} }
  }
}
`,
    });

    it('resolves super.name() from the superclass, not from the calling class', () => {
      const log = 'void fail(String m) { log(m); }';
      const raise = 'void fail(String m) { throw new IllegalStateException(m); }';
      expect(endsIn(superCall(log, raise), ['shop/Ctl.java', 5])).toBe(false);
      expect(endsIn(superCall(raise, log), ['shop/Ctl.java', 5])).toBe(true);
      expect(endsIn(superCall('', raise, 'super.missing();'), ['shop/Ctl.java', 5])).toBe(false);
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
      expect(endsAt(controller('public static void show(long id)'), 6)).toBe(true);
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
    const virtual = branch('stop();', 'void stop() { throw new Error(); }');
    const both = textIndex([entry('V.java', virtual), entry('Other.java', 'class Other { }\n')]);
    expect(endingCalls(both, []).endsIfAt('V.java', 5)).toBe(true);
    expect(read).toEqual([FILE, 'V.java', 'Other.java']);
  });
});
