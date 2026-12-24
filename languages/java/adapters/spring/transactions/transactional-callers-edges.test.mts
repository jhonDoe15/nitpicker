import { afterEach, describe, expect, it } from 'vitest';
import { project, removeProjects } from '../__tests__/spring-config-projects.mts';
import { withoutTransactionalCallers } from './transactional-callers.mts';

const SERVICE = 'src/main/java/shop/Cleanup.java';
const RULE = 'SpringDataWriteWithoutTransaction';

function kept(files: Readonly<Record<string, string>>, line: number, path = SERVICE): number {
  const finding = { tool: 'pmd', rule: RULE, path, location: { line } };
  return withoutTransactionalCallers([finding], {
    projectRoot: project(files, { jpa: false }),
    roots: ['src/main/java', 'src/main/kotlin'],
  }).length;
}

function cleanup(methods: string): string {
  return `package shop;\n@Transactional\nclass Cleanup {\n  public void remove(long id) {}\n${methods}\n}\n`;
}

afterEach(removeProjects);

describe('callers found inside nested blocks and lambdas', () => {
  it('looks through control blocks and initializers to the surrounding method', () => {
    const run =
      '  public void run() {\n    if (ready) {\n      remove(1);\n    } else {\n      remove(2);\n    }\n  }';

    expect(kept({ [SERVICE]: cleanup(run) }, 4)).toBe(0);
  });

  it('keeps the finding for a method that nothing calls', () => {
    expect(kept({ [SERVICE]: cleanup('') }, 4)).toBe(1);
  });

  it('settles callers that call one another', () => {
    const cycle = [
      '  public void first() {\n    remove(1);\n    second();\n  }',
      '  public void second() {\n    first();\n  }',
    ].join('\n');

    expect(kept({ [SERVICE]: cleanup(cycle) }, 4)).toBe(0);
  });

  it('follows a caller to the calls a subclass in another file makes on itself', () => {
    const first = '  public void first() {\n    remove(1);\n  }';
    const nightly =
      'package shop;\nclass Nightly extends Cleanup {\n' +
      '  @Transactional(propagation = Propagation.NOT_SUPPORTED)\n' +
      '  public void run() {\n    first();\n  }\n}\n';

    expect(kept({ [SERVICE]: cleanup(first), 'src/main/java/shop/Nightly.java': nightly }, 4)).toBe(
      1,
    );
  });

  it.each([
    ['new Cleanup().run();', 1],
    ['new shop.Cleanup ()\n      . run();', 1],
    ['new Cleanup <Long> (make) .run();', 1],
    [`new Cleanup${' '.repeat(30)}().run();`, 1],
    ['run();', 0],
  ])('tells a call on a fresh object from one through the proxy: %s', (call, left) => {
    const methods = [
      '  public void run() {\n    remove(1);\n  }',
      `  public void start() {\n    ${call}\n  }`,
    ].join('\n');

    expect(kept({ [SERVICE]: cleanup(methods) }, 4)).toBe(left);
  });

  it('looks through an array initializer to the method around it', () => {
    const run = '  public void run() {\n    int[] ids = {\n      remove(1)\n    };\n  }';

    expect(kept({ [SERVICE]: cleanup(run) }, 4)).toBe(0);
  });

  it('returns findings of other rules without reading the project', () => {
    const findings = [{ tool: 'pmd', rule: 'SpringDataNoFlush', path: SERVICE }];

    expect(withoutTransactionalCallers(findings, { projectRoot: '/nonexistent', roots: [] })).toBe(
      findings,
    );
  });

  it('reads a finding without a line from the start of its file', () => {
    const finding = { tool: 'pmd', rule: RULE, path: SERVICE };

    expect(
      withoutTransactionalCallers([finding], {
        projectRoot: project({ [SERVICE]: cleanup('') }, { jpa: false }),
        roots: ['src/main/java'],
      }),
    ).toEqual([finding]);
  });
});

describe('Kotlin callers', () => {
  const SOURCE = 'src/main/kotlin/shop/Cleanup.kt';

  function source(body: string): string {
    return [
      'package shop',
      'class Cleanup(private val template: TransactionTemplate) {',
      '  fun remove(id: Long) {}',
      '  fun run() {',
      body,
      '  }',
      '}',
    ].join('\n');
  }

  it.each([
    ['a template block', '    template.execute {\n      remove(1)\n    }', 0],
    ['another lambda', '    items.forEach {\n      remove(1)\n    }', 1],
    ['a control block without a template', '    if (ready) {\n      remove(1)\n    }', 1],
  ])('judges a call in %s', (_name, body, expected) => {
    const finding = { tool: 'pmd', rule: 'SpringMultiWriteWithoutTransaction', path: SOURCE };

    expect(
      withoutTransactionalCallers([{ ...finding, location: { line: 3 } }], {
        projectRoot: project({ [SOURCE]: source(body) }, { jpa: false }),
        roots: ['src/main/kotlin'],
      }).length,
    ).toBe(expected);
  });
});
