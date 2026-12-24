import { describe, expect, it } from 'vitest';
import { dropSleepsInFakes } from './latency-fakes.mts';
import { temporaryProjectMaker } from '../../../core/test-support/temporary-roots.mts';

const RULE = 'FixedSleepInTest';
type Sleep = {
  tool: string;
  rule: string;
  path: string;
  identity: string;
  location: { line: number };
};

const projectWith = temporaryProjectMaker('nitpicker-latency-fakes-');

const MAIN = {
  'src/main/java/shop/Gateway.java':
    'package shop;\n\npublic interface Gateway {\n  void charge();\n}\n',
  'src/main/java/shop/base/Store.java': 'package shop.base;\n\npublic class Store {}\n',
  'src/main/kotlin/shop/Clock.kt': 'package shop\n\ninterface Clock\n',
};

function sleepAt(file: string, line: number): Sleep {
  return {
    tool: 'pmd',
    rule: RULE,
    path: file,
    identity: `${file}:${String(line)}`,
    location: { line },
  };
}

function kept(files: Record<string, string>, findings: Sleep[]): string[] {
  const projectRoot = projectWith({ ...MAIN, ...files });
  return dropSleepsInFakes(findings, {
    rule: RULE,
    projectRoot,
    mainRoots: ['src/main/java', 'src/main/kotlin'],
  }).map(({ identity }) => identity);
}

describe('dropSleepsInFakes', () => {
  it('drops a sleep in a test class that implements or extends a main type', () => {
    const fakes = {
      'src/test/java/shop/SlowGateway.java': [
        'package shop;',
        '',
        'final class SlowGateway implements Gateway, java.io.Serializable {',
        '  public void charge() {',
        '    sleep(Duration.ofMillis(50));',
        '  }',
        '}',
      ].join('\n'),
      'src/test/java/shop/SlowStore.java': [
        'package shop;',
        '',
        'import shop.base.Store;',
        '',
        'class SlowStore<T extends Comparable<T>> extends Store implements Clock {',
        '  void load() throws InterruptedException {',
        '    Thread.sleep(50);',
        '  }',
        '}',
      ].join('\n'),
      'src/test/java/shop/OrderTest.java': [
        'package shop;',
        '',
        'class OrderTest {',
        '  Gateway gateway = new Gateway() {',
        '    public void charge() {',
        '      Thread.sleep(5);',
        '    }',
        '  };',
        '}',
      ].join('\n'),
    };

    expect(
      kept(fakes, [
        sleepAt('src/test/java/shop/SlowGateway.java', 5),
        sleepAt('src/test/java/shop/SlowStore.java', 7),
        sleepAt('src/test/java/shop/OrderTest.java', 6),
      ]),
    ).toEqual([]);
  });

  it('keeps a sleep in a test, in a helper of a library type, and outside the fake', () => {
    const files = {
      'src/test/java/shop/GatewayTest.java': [
        'package shop;',
        '',
        'import java.io.InputStream;',
        '',
        'class GatewayTest extends Base {',
        '  @Test',
        '  void charges() {',
        '    Thread.sleep(5);',
        '  }',
        '  static class Slow extends InputStream {',
        '    public int read() {',
        '      Thread.sleep(5);',
        '      return 0;',
        '    }',
        '  }',
        '}',
      ].join('\n'),
      'src/test/java/shop/Base.java': 'package shop;\n\nclass Base {}\n',
      'src/test/java/shop/ChargeIT.java': [
        'package shop;',
        '',
        'class ChargeIT implements Gateway {',
        '  public void charge() {}',
        '  @Test',
        '  void waits() {',
        '    Thread.sleep(5);',
        '  }',
        '}',
      ].join('\n'),
    };
    const findings = [
      sleepAt('src/test/java/shop/GatewayTest.java', 8),
      sleepAt('src/test/java/shop/GatewayTest.java', 12),
      sleepAt('src/test/java/shop/ChargeIT.java', 7),
      { ...sleepAt('src/test/java/shop/SlowGateway.java', 5), rule: 'NegativeWaitInTest' },
    ];

    expect(kept(files, findings)).toEqual(findings.map(({ identity }) => identity));
  });
});

describe('a sleep in a source that is cut off or missing', () => {
  const FAKE = 'src/test/java/shop/SlowGateway.java';

  it.each([
    [
      'whose braces are never closed',
      'class SlowGateway implements Gateway {\n  void a() { sleep(1);',
      [],
    ],
    [
      'beside a class with no body',
      'class SlowGateway implements Gateway { void a() { sleep(1); } }\nclass Cut',
      [],
    ],
  ])('still sees a fake %s', (_case, text, expected) => {
    expect(
      kept({ [FAKE]: `package shop;\n${text}` }, [
        sleepAt(FAKE, text.includes('\n  void') ? 3 : 2),
      ]),
    ).toEqual(expected);
  });

  it('keeps a finding whose file does not exist', () => {
    expect(kept({}, [sleepAt(FAKE, 1)])).toEqual([`${FAKE}:1`]);
  });

  it('takes the innermost type, also when a named class sits inside an anonymous one', () => {
    const text = [
      'package shop;',
      'class Test {',
      '  Object o = new Gateway() {',
      '    class Inner {',
      '      void a() { sleep(1); }',
      '    }',
      '  };',
      '}',
    ].join('\n');

    expect(kept({ [FAKE]: text }, [sleepAt(FAKE, 5)])).toEqual([`${FAKE}:5`]);
  });
});
