import { describe, expect, it } from 'vitest';
import { PROJECT, useScanner, useTempProjects } from '../test-support/temp-projects.mts';
import { readNullFallThroughFindings as read } from './null-fall-through.mts';

const scan = useScanner('nitpicker-jvm-null-', read);
const projectWith = useTempProjects('nitpicker-jvm-null-ends-');

function linesIn(files: Readonly<Record<string, string>>, neverReturns?: readonly string[]) {
  const policy = neverReturns === undefined ? {} : { neverReturns };
  return read(projectWith(files), { projects: [PROJECT], kotlin: false, policy }).map(
    ({ path: file, location }) => `${file}:${String(location.line)}`,
  );
}

function java(body: string) {
  return scan(
    'src/main/java/shop/Writer.java',
    `package shop;\nclass Writer {\n${body}\n}\n`,
    false,
  ).map(({ location }) => location.line);
}

function kotlin(body: string) {
  return scan(
    'src/main/kotlin/shop/Writer.kt',
    `package shop\nclass Writer {\n${body}\n}\n`,
    true,
  ).map(({ location }) => location.line);
}

describe('NullBranchFallThrough in Java', () => {
  it('reports the Defects4J shape: a null branch that writes and falls through to a dereference', () => {
    const findings = scan(
      'src/main/java/shop/Writer.java',
      `package shop;
class Writer {
  void write(Object value, String format) {
    if (value == null) {
      out.append("null");
    }
    String chosen = format;
    if (chosen == null) {
      chosen = formats.get(value.getClass());
    }
    out.append(String.format(chosen, value));
  }
}
`,
      false,
    );
    expect(findings.map(({ rule, location }) => `${rule}:${String(location.line)}`)).toEqual([
      'NullBranchFallThrough:4',
    ]);
    expect(findings[0]?.message).toBe(
      'The null branch handles `value` and then falls through to `value.getClass()`, which uses `value`; add `return` (or an `else`) so the null case is handled once. If this is intended, add {"rule":"pmd/NullBranchFallThrough","paths":["src/main/java/shop/Writer.java"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('reports a log-then-continue branch, a reversed check and a field', () => {
    expect(
      java(`  void a(String s) {
    if (s == null) log.warn("missing");
    use(s.trim());
  }
  void b(String s) {
    if (null == s) {
      log.warn("missing");
    }
    use(s.length());
  }
  void c() {
    if (this.name == null) {
      log.warn("missing");
    }
    use(this.name.length());
  }`),
    ).toEqual([4, 8, 14]);
  });

  it('reports unboxing, iteration and a repeat of the branch call', () => {
    expect(
      java(`  int a(Integer n) {
    if (n == null) {
      log.warn("none");
    }
    return n + 1;
  }
  void b(List<String> items) {
    if (items == null) {
      log.warn("none");
    }
    for (String item : items) {
      use(item);
    }
  }
  void c(String value) {
    if (value == null) {
      out.append("null");
    }
    out.append(value);
  }`),
    ).toEqual([4, 10, 18]);
  });

  it('does not report a branch that leaves, assigns, has an else or does nothing', () => {
    expect(
      java(`  void a(String s) {
    if (s == null) {
      log.warn("missing");
      return;
    }
    use(s.trim());
  }
  void b(String s) {
    if (s == null) {
      throw new IllegalArgumentException("s");
    }
    use(s.trim());
  }
  void c(String s) {
    if (s == null) {
      log.warn("missing");
      s = "";
    }
    use(s.trim());
  }
  void d(String s) {
    if (s == null) {
      log.warn("missing");
    } else {
      use(s.trim());
    }
  }
  void e(String s) {
    if (s == null) {
    }
    use(s.trim());
  }
  void f(String s) {
    if (s == null) {
      System.exit(1);
    }
    use(s.trim());
  }
  void g(List<String> items) {
    for (String s : items) {
      if (s == null) {
        log.warn("missing");
        continue;
      }
      use(s.trim());
    }
  }`),
    ).toEqual([]);
  });

  it('does not report null-safe or guarded later uses', () => {
    expect(
      java(`  void a(Object v) {
    if (v == null) {
      log.warn("missing");
    }
    use(String.valueOf(v), Objects.toString(v), "" + v, v == other);
  }
  void b(String v) {
    if (v == null) {
      log.warn("missing");
    }
    if (v != null) {
      use(v.trim());
    }
  }
  void c(String v) {
    if (v == null) {
      log.warn("missing");
    }
    v = normalise(v);
    use(v.trim());
  }
  void d(String v, String w) {
    if (v == null) {
      log.warn("missing");
    }
    use(w.trim());
  }
  void e(String v) {
    if (v == null && flag) {
      log.warn("missing");
    }
    use(v.trim());
  }`),
    ).toEqual([]);
  });
});

describe('NullBranchFallThrough in Kotlin', () => {
  it('reports a branch that logs and then uses the value', () => {
    expect(
      kotlin(`  fun a(name: String?) {
    if (name == null) {
      log.warn("missing")
    }
    use(name!!.trim())
  }
  fun b(name: String?) {
    if (name == null) log.warn("missing")
    println(name!!.length)
  }`),
    ).toEqual([4, 10]);
  });

  it('does not report leaving, else or null-safe forms', () => {
    expect(
      kotlin(`  fun a(name: String?) {
    if (name == null) {
      log.warn("missing")
      return
    }
    use(name.trim())
  }
  fun b(name: String?) {
    if (name == null) {
      log.warn("missing")
    } else {
      use(name.trim())
    }
  }
  fun c(name: String?) {
    if (name == null) {
      log.warn("missing")
    }
    use(name?.trim() ?: "")
  }
  fun d(name: String?) {
    if (name == null) {
      log.warn("missing")
    }
    use(name.orEmpty())
  }`),
    ).toEqual([]);
  });
});

describe('NullBranchFallThrough with lazily initialised fields', () => {
  it('stays quiet when a field branch calls a method that may set it', () => {
    expect(
      java(`  Conn conn;
  Object q() {
    if (conn == null) {
      connect();
    }
    return conn.query();
  }
  Object r() {
    if (this.conn == null) {
      this.connect();
    }
    return this.conn.query();
  }`),
    ).toEqual([]);
  });

  it('reports a field whose branch only writes a placeholder, and a local that a call cannot set', () => {
    expect(
      java(`  Conn conn;
  Object q() {
    if (conn == null) {
      out.append("none");
    }
    return conn.query();
  }
  Object r(Conn local) {
    if (local == null) {
      connect();
    }
    return local.query();
  }
  Object s() {
    Conn made = make();
    if (made == null) {
      connect();
    }
    return made.query();
  }`),
    ).toEqual([5, 11, 18]);
  });

  it.each(['object', 'object : Base()', 'object : Listener'])(
    'reads a property of a Kotlin `%s` expression as a field',
    (head) => {
      const lazy = `var conn: Conn? = null\n    init {\n      ${LAZY}\n    }`;

      expect(kotlin(`  val holder = ${head} {\n    ${lazy}\n  }`)).toEqual([]);
    },
  );

  it('reports a local of a top-level Kotlin initializer, which no type declares', () => {
    const top = `val rows = run {\n  val conn = find()\n  ${LAZY}\n}\n`;

    expect(
      scan('src/main/kotlin/shop/Top.kt', `package shop\n${top}`, true).map(
        ({ location }) => location.line,
      ),
    ).toEqual([4]);
  });

  it('stays quiet for a Kotlin property set by a call', () => {
    expect(
      kotlin(`  var conn: Conn? = null
  fun q(): Any {
    if (conn == null) {
      connect()
    }
    return conn!!.query()
  }`),
    ).toEqual([]);
  });
});

describe('NullBranchFallThrough and calls that never return', () => {
  const ctl = 'src/main/java/shop/Orders.java';
  const base = {
    'src/main/java/shop/Base.java': `package shop;
import play.mvc.Controller;
public class Base extends Controller {
  static void fail(String reason) { renderJSON(reason); }
}
`,
  };
  const orders = (branch: string, extra = '') => `package shop;
class Orders extends Base {
  ${extra}
  static void show(long id) {
    Order order = Order.findById(id);
    if (order == null) {
      ${branch}
    }
    renderJSON(order.summary());
  }
}
`;

  it.each([
    ['a Play render call', 'renderJSON("not found");'],
    ['notFound', 'notFound();'],
    ['a helper that only throws', 'reject("not found");'],
    ['a lambda held in a local variable that renders', 'onAbsent.accept("not found");'],
  ])('does not report a null branch that ends in %s', (_, branch) => {
    const extra =
      'static void reject(String why) { log.error(why); throw new IllegalStateException(why); }';
    const lambda = branch.startsWith('onAbsent')
      ? 'java.util.function.Consumer<String> onAbsent = message -> { renderJSON(message); };'
      : '';
    const body = orders(branch, extra).replace(
      'Order order = Order.findById(id);',
      `${lambda} Order order = Order.findById(id);`,
    );
    expect(linesIn({ ...base, [ctl]: body })).toEqual([]);
  });

  it.each([
    ['only sets a status value', 'status = "not found";'],
    ['only adds a validation message', 'validation.addError("order", "missing");'],
    ['calls a helper that renders on some paths only', 'maybeFail("not found");'],
    ['calls a lambda that only logs', 'onAbsent.accept("not found");'],
  ])('still reports a null branch that %s', (_, branch) => {
    const extra = 'static void maybeFail(String why) { if (strict) { renderJSON(why); } }';
    const lambda = branch.startsWith('onAbsent')
      ? 'java.util.function.Consumer<String> onAbsent = message -> { log.warn(message); };'
      : '';
    const body = orders(branch, extra).replace(
      'Order order = Order.findById(id);',
      `${lambda} Order order = Order.findById(id);`,
    );
    expect(linesIn({ ...base, [ctl]: body })).toEqual([`${ctl}:6`]);
  });

  it('still reports the second of two null guards on one line when only the first leaves', () => {
    const body = orders(
      'log("none");',
      'private static void fail(String m) { throw new IllegalStateException(m); }',
    ).replace('if (order == null) {', 'if (id == 0) { fail("id"); } if (order == null) {');
    expect(linesIn({ ...base, [ctl]: body })).toEqual([`${ctl}:6`]);
  });

  it('needs java.neverReturns for a helper the base class declares', () => {
    const body = orders('fail("not found");');
    expect(linesIn({ ...base, [ctl]: body })).toEqual([`${ctl}:6`]);
    expect(linesIn({ ...base, [ctl]: body }, ['shop.Base.fail'])).toEqual([]);
  });

  it('still reports a Play 2 result call, which returns', () => {
    const play2 = `package shop;
import play.mvc.Controller;
import play.mvc.Result;
class Orders extends Controller {
  Result show(long id) {
    Order order = Order.findById(id);
    if (order == null) {
      notFound("none");
    }
    return ok(order.summary());
  }
}
`;
    expect(linesIn({ [ctl]: play2 })).toEqual([`${ctl}:7`]);
  });

  it('reads configured never-returning methods from java.neverReturns', () => {
    const configured = `package shop;
import shop.web.Halt;
class Orders {
  void show(Order order) {
    if (order == null) {
      Halt.stop("none");
    }
    use(order.summary());
  }
}
`;
    expect(linesIn({ [ctl]: configured }, ['shop.web.Halt.stop'])).toEqual([]);
    expect(linesIn({ [ctl]: configured })).toEqual([`${ctl}:5`]);
  });
});

const LAZY = 'if (conn == null) { connect(); } conn.query();';

describe('NullBranchFallThrough in initializer blocks', () => {
  it.each([
    ['a static block', `static Conn conn;\nstatic { ${LAZY} }`],
    ['an instance block', `Conn conn;\n{ ${LAZY} }`],
    ['a block of a nested class', `static class Inner { static Conn conn; static { ${LAZY} } }`],
    ['a block of an anonymous class', `Object o = new Object() { Conn conn; { ${LAZY} } };`],
    ['a nested block', `static Conn conn;\nstatic { try { ${LAZY} } finally { done(); } }`],
  ])('allows lazy initialisation of a field in %s', (_name, body) => {
    expect(java(body)).toEqual([]);
  });

  it('does not read a variable named record as a type declaration', () => {
    const loop = `for (Object record : all()) { ${LAZY} }`;
    expect(java(`static { Conn conn = find();\n${loop} }`)).toEqual([4]);
  });

  it('still reports a local of a static block', () => {
    expect(java(`static { Conn conn = find();\n${LAZY} }`)).toEqual([4]);
  });
});
