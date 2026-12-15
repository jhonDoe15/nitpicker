import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { fieldOf, listOf, numberOr } from '../../../../../shared/values/readers.mts';
import { lazyNullFacts, withoutNeverReturningNulls, type NullFacts } from './never-returns.mts';
import { withoutSourceBackedSpotbugs } from './spotbugs-log.mts';

const { temporaryRoot } = useGitFixtures();
const FILE = 'src/main/java/demo/Ctl.java';

function finding(line: number, ruleId = 'NP_NULL_ON_SOME_PATH', variable = 'order') {
  return {
    ruleId,
    message: { arguments: [variable, 'demo.Ctl.show(long)'] },
    locations: [
      {
        physicalLocation: { artifactLocation: { uri: FILE }, region: { startLine: line } },
        logicalLocations: [{ name: variable, kind: 'variable' }],
      },
    ],
  };
}

function lineOf(result: unknown): number {
  const location = fieldOf(listOf(fieldOf(result, 'locations'))[0], 'physicalLocation');
  return numberOr(fieldOf(fieldOf(location, 'region'), 'startLine'), 0);
}

function keptIn(
  files: Readonly<Record<string, string>>,
  lines: readonly number[],
  neverReturns: readonly string[] = [],
): number[] {
  const root = temporaryRoot('never-returns-');
  writeFiles(root, files);
  return withoutNeverReturningNulls(
    lines.map((line) => finding(line)),
    { projectRoot: root, sourceRoots: ['src/main/java'] },
    neverReturns,
  ).map(lineOf);
}

function kept(source: string, ...lines: number[]): number[] {
  return keptIn({ [FILE]: source }, lines);
}

const PROJECT_METHOD = `package demo;
class Ctl {
    static void notFound(String msg) { throw new IllegalStateException(msg); }

    static String show(long id) {
        Order order = find(id);
        if (order == null) {
            notFound("no order " + id);
        }
        return order.name;
    }

    static String quiet(long id) {
        Order order = find(id);
        if (order == null) {
            log("missing");
        }
        return order.name;
    }
}
`;

describe('withoutNeverReturningNulls', () => {
  it('drops a null dereference after a branch that calls a method which always throws', () => {
    expect(kept(PROJECT_METHOD, 10)).toEqual([]);
  });

  it('keeps a null dereference when the null branch returns normally', () => {
    expect(kept(PROJECT_METHOD, 17)).toEqual([17]);
  });

  it.each([
    {
      name: 'keeps the finding when the variable is reassigned after the branch',
      source: `class Ctl {
    static void stop() { throw new IllegalStateException(); }
    static String show(Order order) {
        if (order == null) {
            stop();
        }
        order = other();
        return order.name;
    }
}
`,
      line: 8,
    },
    {
      name: 'keeps a method that only throws on some paths',
      source: `class Ctl {
    static void maybe(boolean fail) { if (fail) { throw new IllegalStateException(); } }
    static String show(Order order) {
        if (order == null) {
            maybe(true);
        }
        return order.name;
    }
}
`,
      line: 7,
    },
    {
      name: 'ignores the Play method names outside a Play controller',
      source: `class Orders {
    static String show(long id) {
        Order order = find(id);
        if (order == null) {
            notFound("no order " + id);
        }
        return order.name;
    }
}
`,
      line: 7,
    },
    {
      name: 'keeps the finding after a logger or other receiver call that shares a Play name',
      source: `import play.mvc.Controller;
class Orders extends Controller {
    static String show(long id) {
        Order order = find(id);
        if (order == null) {
            Logger.error("missing");
        }
        return order.name;
    }
}
`,
      line: 8,
    },
    {
      name: 'keeps the finding after a Play 2 result helper, which returns',
      source: `import play.mvc.Controller;
import play.mvc.Result;
class Orders extends Controller {
    Result show(long id) {
        Order order = find(id);
        if (order == null) {
            ok("none");
        }
        return ok(order.name);
    }
}
`,
      line: 9,
    },
  ])('$name', ({ source, line }) => {
    expect(kept(source, line)).toEqual([line]);
  });

  it('knows the Play controller methods that end the request', () => {
    const source = `import play.mvc.Controller;
class Orders extends Controller {
    static void show(long id) {
        Order order = find(id);
        if (order == null || order.hidden) {
            notFound("no order " + id);
        }
        renderJSON(order.name);
    }
}
`;

    expect(kept(source, 8)).toEqual([]);
  });

  it('accepts the declaring class as receiver of a project method that always throws', () => {
    const source = `class Ctl {
    static void stop() { throw new IllegalStateException(); }
    static String show(Order order) {
        if (order == null) {
            Ctl.stop();
        }
        return order.name;
    }
    static String other(Order order) {
        if (order == null) {
            helper.stop();
        }
        return order.name;
    }
}
`;

    expect(kept(source, 7, 13)).toEqual([13]);
  });

  it('returns the findings untouched when none is a null finding, and keeps one without its source', () => {
    const roots = { projectRoot: temporaryRoot('never-returns-'), sourceRoots: ['src/main/java'] };
    const other = finding(10, 'DM_DEFAULT_ENCODING');

    expect(withoutNeverReturningNulls([other], roots)).toEqual([other]);
    expect(withoutNeverReturningNulls([finding(10)], roots).map(lineOf)).toEqual([10]);
    const nowhere = { ruleId: 'NP_NULL_ON_SOME_PATH', message: { arguments: ['order'] } };
    expect(withoutNeverReturningNulls([nowhere], roots)).toEqual([nowhere]);
  });

  it('reads a reversed null test and a finding that names no variable', () => {
    const source = `class Ctl {
    static void stop() { throw new IllegalStateException(); }
    static String show(Order order) {
        if (null == order) {
            stop();
        }
        return order.name;
    }
}
`;
    const root = temporaryRoot('never-returns-');
    writeFiles(root, { [FILE]: source });
    const unnamed = {
      ruleId: 'NP_NULL_ON_SOME_PATH',
      message: { arguments: [] },
      locations: [
        { physicalLocation: { artifactLocation: { uri: FILE }, region: { startLine: 7 } } },
      ],
    };
    const roots = { projectRoot: root, sourceRoots: ['src/main/java'] };

    expect(withoutNeverReturningNulls([finding(7), unnamed], roots)).toEqual([]);
  });

  it('keeps other rules and findings about another variable', () => {
    const root = temporaryRoot('never-returns-');
    writeFiles(root, { [FILE]: PROJECT_METHOD });
    const others = [
      finding(10, 'DM_DEFAULT_ENCODING'),
      finding(10, 'NP_NULL_ON_SOME_PATH', 'other'),
    ];

    expect(
      withoutNeverReturningNulls(others, { projectRoot: root, sourceRoots: ['src/main/java'] }),
    ).toHaveLength(2);
  });

  describe('a Play 1.x controller reached through a project base class', () => {
    const base = {
      'src/main/java/demo/Base.java': `package demo;
import play.mvc.Controller;
import play.mvc.results.Result;
public class Base extends Controller {
    static void fail(String reason) { renderJSON(reason); }
}
`,
    };
    const ctl = (branch: string) => `package demo;
class Ctl extends Base {
    static void show(long id) {
        Order order = find(id);
        if (order == null) {
            ${branch}
        }
        renderJSON(order.name);
    }
}
`;

    it.each([
      ['renders', 'renderJSON("none");'],
      ['answers with forbidden', 'forbidden();'],
    ])('drops the finding when the null branch %s', (_, branch) => {
      expect(keptIn({ ...base, [FILE]: ctl(branch) }, [8])).toEqual([]);
    });

    it.each([
      ['only sets an error value', 'response.error = "none";'],
      ['only logs', 'Logger.error("none");'],
      ['renders on some paths only', 'if (strict) { renderJSON("none"); }'],
    ])('keeps the finding when the null branch %s', (_, branch) => {
      expect(keptIn({ ...base, [FILE]: ctl(branch) }, [8])).toEqual([8]);
    });

    it('needs java.neverReturns for a helper the base class declares', () => {
      const files = { ...base, [FILE]: ctl('fail("none");') };
      expect(keptIn(files, [8])).toEqual([8]);
      expect(keptIn(files, [8], ['demo.Base.fail'])).toEqual([]);
    });

    it('keeps the finding when another module of the build uses the Play 2 API', () => {
      const root = temporaryRoot('never-returns-');
      const home = 'package web;\nimport play.mvc.Result;\nclass Home { }\n';
      writeFiles(root, {
        ...base,
        [FILE]: ctl('forbidden();'),
        'web/src/main/java/Home.java': home,
      });
      const module = { projectRoot: root, sourceRoots: ['src/main/java'] };
      const log = { runs: [{ results: [finding(8)] }] };
      const kept = (facts: () => NullFacts) => {
        const filtered = withoutSourceBackedSpotbugs(log, module, facts);
        return listOf(fieldOf(listOf(fieldOf(filtered, 'runs'))[0], 'results')).length;
      };
      const every = { ...module, sourceRoots: ['src/main/java', 'web/src/main/java'] };
      const shared = lazyNullFacts(every, []);
      expect(kept(lazyNullFacts(module, []))).toBe(0);
      expect(kept(shared)).toBe(1);
      expect(shared()).toBe(shared());
    });
  });

  it('resolves a helper name in its own class, not in another class that declares it', () => {
    const quiet = `package demo;
class Quiet {
    static void fail(String reason) { log(reason); }
    static String show(Order order) {
        if (order == null) {
            fail("none");
        }
        return order.name;
    }
}
`;
    const loud = `package demo;
class Ctl {
    static void fail(String reason) { log(reason); throw new IllegalStateException(reason); }
    static String show(Order order) {
        if (order == null) {
            fail("none");
        }
        return order.name;
    }
}
`;
    const files = { [FILE]: loud, 'src/main/java/demo/Quiet.java': quiet };

    expect(keptIn(files, [8])).toEqual([]);
    expect(keptIn({ [FILE]: quiet, 'src/main/java/demo/Ctl2.java': loud }, [8])).toEqual([8]);
  });

  it('accepts a nested class as receiver of a helper that always throws', () => {
    const source = `package demo;
class Ctl {
    static class Checks { static void reject(String why) { throw new IllegalArgumentException(why); } }
    static String show(Order order) {
        if (order == null) {
            Ctl.Checks.reject("none");
        }
        return order.name;
    }
}
`;

    expect(kept(source, 8)).toEqual([]);
  });

  describe('java.neverReturns', () => {
    const source = `package demo;
import demo.web.Halt;
class Ctl extends demo.web.Page {
    static String show(Order order) {
        if (order == null) {
            Halt.stop("none");
        }
        return order.name;
    }
    static String list(Order order) {
        if (order == null) {
            abort();
        }
        return order.name;
    }
}
`;
    const configured = ['demo.web.Halt.stop', 'demo.web.Page.abort'];

    it('treats a configured method, called on its class or inherited, as an exit', () => {
      expect(keptIn({ [FILE]: source }, [8, 14], configured)).toEqual([]);
    });

    it('keeps both findings without the setting, since the methods live outside the sources', () => {
      expect(keptIn({ [FILE]: source }, [8, 14])).toEqual([8, 14]);
    });

    it('keeps a call to a configured method name on another class', () => {
      expect(keptIn({ [FILE]: source }, [8, 14], ['demo.web.Other.stop'])).toEqual([8, 14]);
    });
  });
});

describe('NP_NULL_PARAM_DEREF after a branch that never returns', () => {
  const source = `package demo;
import play.mvc.Controller;
class Ctl extends Controller {
    static void store(String code) {
        Long shelf = shelfFor(code);
        if (shelf == null) {
            renderJSON("no shelf");
        }
        place(code, shelf);
    }
    static void count(String code) {
        Long shelf = shelfFor(code);
        if (shelf == null) {
            log("no shelf");
        }
        place(code, shelf);
    }
}
`;

  const RULES = [
    'NP_NULL_PARAM_DEREF',
    'NP_NULL_PARAM_DEREF_NONVIRTUAL',
    'NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS',
  ];

  function keptParameters(...lines: number[]): number[] {
    const root = temporaryRoot('never-returns-');
    writeFiles(root, { [FILE]: source });
    return withoutNeverReturningNulls(
      lines.flatMap((line) => RULES.map((rule) => finding(line, rule, 'shelf'))),
      { projectRoot: root, sourceRoots: ['src/main/java'] },
    ).map(lineOf);
  }

  it('drops the null argument that only a rendering branch could pass', () => {
    expect(keptParameters(9)).toEqual([]);
  });

  it('keeps the null argument when the null branch only logs and goes on', () => {
    expect(keptParameters(16)).toEqual([16, 16, 16]);
  });
});

describe('a null check that does not run on every path to the dereference', () => {
  const source = `package demo;
class Ctl {
    private static void fail(String m) { throw new IllegalStateException(m); }
    static void ship(Order o) { o.go(); }
    static void chained(boolean c, Order y) {
        Order z = c ? null : y;
        if (c) { log("x"); } else if (z == null) { fail("missing"); }
        ship(z);
        z.go();
    }
    static void cases(boolean c, Order y, int k) {
        Order z = c ? null : y;
        switch (k) {
            case 1: log("one"); if (z == null) { fail("missing"); } break;
            case 2: ship(z); z.go(); break;
        }
    }
    static void nested(boolean c, boolean strict, Order y) {
        Order z = c ? null : y;
        if (strict) if (z == null) fail("missing");
        z.go();
    }
    static void joined(boolean c, boolean strict, Order y) {
        Order z = c ? null : y;
        if ((z == null || z.empty) && strict) { fail("missing"); }
        ship(z);
        z.go();
    }
    static void plain(boolean c, Order y) {
        Order z = c ? null : y;
        if (z == null) { fail("missing"); }
        ship(z);
        z.go();
    }
}
class Other { void fail(String m) { } }
`;
  const SOME_PATH = 'NP_NULL_ON_SOME_PATH';
  const PARAMETER = 'NP_NULL_PARAM_DEREF_NONVIRTUAL';

  function keptRules(...found: (readonly [number, string])[]): string[] {
    const root = temporaryRoot('never-returns-');
    writeFiles(root, { [FILE]: source });
    return withoutNeverReturningNulls(
      found.map(([line, rule]) => finding(line, rule, 'z')),
      { projectRoot: root, sourceRoots: ['src/main/java'] },
    ).map((result) => `${String(lineOf(result))} ${String(fieldOf(result, 'ruleId'))}`);
  }

  it.each([
    ['an else if', 8, 9],
    ['an earlier case of the same switch', 15, 15],
    ['a term under &&', 26, 27],
  ])('keeps reporting after a guard in %s', (_, call, use) => {
    const found = [
      [use, SOME_PATH],
      [call, PARAMETER],
    ] as const;
    expect(keptRules(...found)).toEqual(found.map(([line, rule]) => `${String(line)} ${rule}`));
  });

  it('keeps reporting after a guard nested without braces under another condition', () => {
    expect(keptRules([21, SOME_PATH])).toEqual([`21 ${SOME_PATH}`]);
  });

  it('drops both findings after a plain guard in the enclosing block', () => {
    expect(keptRules([33, SOME_PATH], [32, PARAMETER])).toEqual([]);
  });
});
