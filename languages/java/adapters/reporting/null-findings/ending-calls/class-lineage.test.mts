import { describe, expect, it } from 'vitest';
import { textIndex } from '../../source-facts/source-index.mts';
import { endingCalls } from './ending-calls.mts';

// The class facts ending-calls.mts relies on, seen through endingCalls: how a class name resolves,
// which supertypes and call sites can send a call to another method, and when nothing is known.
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

describe('class facts for ending calls', () => {
  it('skips a listed file it cannot read while it scans the project', () => {
    const text = `package demo;
import play.mvc.Controller;
class Ctl extends Controller implements Api {
  private static void stop() { throw new Error(); }
  static void show(Object value) {
    if (value == null) { Ctl.stop(); }
    if (value == null) { notFound(); }
  }
}
`;
    const known = textIndex([{ file: FILE, text: `${text}interface Api { }\n` }]);
    const ending = endingCalls({ files: () => ['Gone.java', FILE], source: known.source }, []);

    expect(ending.endsIfAt(FILE, 6)).toBe(true);
    expect(ending.endsIfAt(FILE, 7)).toBe(true);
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
class Ctl {
  void show(Object value) {
    if (value == null) { Helper.fail("x"); }
  }
}
`;

    it('keeps reporting a static helper inherited from a project superclass', () => {
      const inherited = caller('import b.Helper;')
        .replace('class Ctl {', 'class Ctl extends Helper {')
        .replace('Helper.fail', 'fail');
      expect(endsIn({ ...helpers, 'c/Ctl.java': inherited }, ['c/Ctl.java', 5])).toBe(false);
    });

    it('resolves a class name through the imports, not by its simple name alone', () => {
      expect(
        endsIn({ ...helpers, 'c/Ctl.java': caller('import a.Helper;') }, ['c/Ctl.java', 5]),
      ).toBe(false);
      expect(
        endsIn({ ...helpers, 'c/Ctl.java': caller('import b.Helper;') }, ['c/Ctl.java', 5]),
      ).toBe(true);
    });

    it('keeps reporting when two wildcard imports offer the class', () => {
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

    it.each(['Halt.stop();', 'super.stop();'])(
      'looks up no class for %s made outside a class it knows',
      (call) => {
        const text = `enum Mode {
  ON;
  void show(Object value) {
    if (value == null) { ${call} }
  }
}
`;
        expect(endsAt(text, 4, ['Halt.stop'])).toBe(false);
      },
    );
  });

  describe('methods a subclass, an overload or a call site can redirect', () => {
    const pair = (
      parent: string,
      own: string,
      call: string,
      header = 'class Ctl extends Base',
    ) => ({
      'shop/Base.java': `package shop;\n${parent}\n`,
      'shop/Ctl.java': `package shop;
${header} {
  ${own}
  void show(Object value) {
    if (value == null) { ${call} }
  }
}
`,
    });
    const raise = 'private void fail(String m) { throw new IllegalStateException(m); }';

    it('keeps reporting a call that an inherited overload takes', () => {
      const parent = 'class Base { protected void fail(int code) { status = code; } }';
      expect(endsIn(pair(parent, raise, 'fail(404);'), ['shop/Ctl.java', 5])).toBe(false);
      expect(endsIn(pair('class Base { }', raise, 'fail("x");'), ['shop/Ctl.java', 5])).toBe(true);
    });

    it('keeps reporting a call that a default method of an implemented interface may take', () => {
      const parent = `interface Fallback { default void fail(int code) { } }
interface Base extends Other, Fallback { }
interface Other { }`;
      const files = pair(parent, raise, 'fail(404);', 'class Ctl implements Other, Base');
      const other = { 'lib/Other.java': 'package lib;\npublic interface Other { }\n' };
      expect(endsIn({ ...files, ...other }, ['shop/Ctl.java', 5])).toBe(false);
      const plain = pair(parent, raise, 'fail(404);', 'class Ctl implements Other');
      expect(endsIn(plain, ['shop/Ctl.java', 5])).toBe(true);
    });

    it.each([
      ['an overridable instance helper, which a subclass may replace', 'class Base', 'void'],
      [
        'a helper of a class it cannot resolve the superclass of',
        'class Base extends Missing',
        'private void',
      ],
    ])('keeps reporting %s', (_, header, modifiers) => {
      const files = {
        'shop/Base.java': `package shop;
import other.*;
import more.*;
${header} {
  ${modifiers} onMissing() { throw new IllegalStateException(); }
  void show(Object value) {
    if (value == null) { onMissing(); }
  }
}
`,
        'other/Missing.java': 'package other;\npublic class Missing { }\n',
        'more/Missing.java': 'package more;\npublic class Missing { }\n',
      };
      expect(endsIn(files, ['shop/Base.java', 7])).toBe(false);
      expect(endsIn(files, ['shop/Base.java', 7], ['shop.Base.onMissing'])).toBe(true);
    });

    it('takes an instance helper of a final class as an exit', () => {
      const files = pair(
        'class Base { }',
        'void fail(String m) { throw new Error(m); }',
        'fail("x");',
      );
      const final = {
        'shop/Ctl.java': files['shop/Ctl.java'].replace('class Ctl', 'final class Ctl'),
      };
      expect(endsIn({ ...files, ...final }, ['shop/Ctl.java', 5])).toBe(true);
    });

    it('takes super.name() as an exit only through java.neverReturns', () => {
      const thrown = 'class Base { static void fail(String m) { throw new Error(m); } }';
      const files = pair(thrown, '', 'super.fail("x");');
      expect(endsIn(files, ['shop/Ctl.java', 5])).toBe(false);
      expect(endsIn(files, ['shop/Ctl.java', 5], ['shop.Base.fail'])).toBe(true);
      expect(endsIn(files, ['shop/Ctl.java', 5], ['shop.Ctl.fail'])).toBe(false);
    });

    const outer = (inner: string) => `class Ctl {
  static void fail(String m) { throw new IllegalStateException(m); }
${inner}
}
`;
    it.each([
      [
        'an anonymous class',
        '  void show(Object value) { submit(new Base() { void run() {\n if (value == null) { fail("x"); } } }); }',
      ],
      [
        'a nested enum',
        '  enum Mode { A; void run(Object v) {\n if (v == null) { fail("x"); } } }',
      ],
      [
        'a nested interface',
        '  interface Api { default void run(Object v) {\n if (v == null) { fail("x"); } } }',
      ],
      [
        'a local class',
        '  void show() { class Local { static void fail(String m) { throw new Error(m); }\n void run(Object v) { if (v == null) { fail("x"); } } } }',
      ],
    ])('keeps reporting a call made inside %s', (_, inner) => {
      expect(endsAt(outer(inner), 4)).toBe(false);
    });

    it('takes the same call as an exit in a member class with its own helper', () => {
      const member = `  static class Part { private static void fail(String m) { throw new Error(m); }
  void run(Object v) {\n if (v == null) { fail("x"); } } }`;
      expect(endsAt(outer(member), 5)).toBe(true);
    });
  });

  describe('java.neverReturns applies where the call binds', () => {
    const responses =
      'package demo;\npublic class Responses { public static void fail(String m) { } }\n';
    const ctl = (own: string, nested: string) => `package demo;
class Ctl extends Responses {
  ${own}
  ${nested} void show(Object value) {
    if (value == null) { fail("x"); }
  }${nested === '' ? '' : ' }'}
}
`;
    const lenient = 'void fail(String m) { log(m); }';
    it.each([
      ['a nested class declares its own method of that name', '', `class Row { ${lenient}`],
      ['the calling class hides it with its own', `public static ${lenient}`, ''],
    ])('keeps reporting when %s', (_, own, nested) => {
      const at = ['demo/Ctl.java', 5] as const;
      const files = { 'demo/Responses.java': responses };
      const config = ['demo.Responses.fail'];
      expect(endsIn({ ...files, 'demo/Ctl.java': ctl(own, nested) }, at, config)).toBe(false);
      const plain = ctl('', nested.replace(lenient, ''));
      expect(endsIn({ ...files, 'demo/Ctl.java': plain }, at, config)).toBe(true);
    });

    it.each([
      ['an anonymous class of a type that declares its own', 'Object o = new Lenient2() {'],
      ['an anonymous class that declares its own', `Runnable r = new Runnable() { ${lenient}`],
      ['an anonymous class, through super', 'Object o = new Runnable() {', 'super.fail'],
      ['a nested enum', 'enum Kind { A;'],
      ['a nested interface', 'interface Check { default'],
      [
        'a nested class that inherits a default method of that name',
        'class Row implements Lenient {',
      ],
      ['a nested class with an interface outside the sources', 'class Row implements Outside {'],
    ])('keeps reporting a call made inside %s', (_, nested, call = 'fail') => {
      const files = {
        'demo/Responses.java': responses,
        'demo/Lenient.java': `package demo;\ninterface Lenient { default ${lenient} }\n`,
        'demo/Lenient2.java': `package demo;\nclass Lenient2 { ${lenient} }\n`,
        'demo/Ctl.java': ctl('', nested).replace('fail("x")', `${call}("x")`),
      };
      expect(endsIn(files, ['demo/Ctl.java', 5], ['demo.Responses.fail'])).toBe(false);
    });
  });

  describe('supertypes outside the sources', () => {
    const helper = (header: string, name = 'log') => `package demo;
import javax.servlet.http.HttpServlet;
import play.mvc.Controller;
${header} {
  private void ${name}(String m, int code) { throw new IllegalStateException(m); }
  void show(Object value, Exception e) {
    if (value == null) { ${name}("missing", e); }
  }
}
`;
    it.each([
      [
        'a library superclass may declare an overload',
        'public class Ctl extends HttpServlet',
        'log',
      ],
      [
        'a library interface may declare one',
        'public class Ctl implements java.io.Serializable',
        'log',
      ],
      ['the Play controller declares the name', 'public class Ctl extends Controller', 'flash'],
      ['Object declares the name', 'public class Ctl', 'wait'],
    ])('keeps reporting a private helper when %s', (_, header, name) => {
      expect(endsAt(helper(header, name), 7)).toBe(false);
    });

    it('takes a private helper of a Play controller with a name the controller lacks', () => {
      expect(endsAt(helper('public class Ctl extends Controller'), 7)).toBe(true);
    });
  });
});
