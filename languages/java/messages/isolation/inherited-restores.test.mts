import { describe, expect, it } from 'vitest';
import { dropRestoredBySuperclass } from './inherited-restores.mts';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';

const ROOTS = ['src/test/java', 'src/main/java'];
const RULE = 'GlobalStateLeakInTest';

const projectWith = temporaryProjectMaker('nitpicker-inherited-restores-');

function finding(file: string, line: number, rule = RULE) {
  return { tool: 'pmd', rule, path: file, location: { line } };
}

function kept(files: Record<string, string>, findings: ReturnType<typeof finding>[]): string[] {
  const projectRoot = projectWith(files);
  return dropRestoredBySuperclass(findings, { projectRoot, roots: ROOTS }).map(
    ({ path: file, location }) => `${file}:${String(location.line)}`,
  );
}

const TEST = [
  'package shop;',
  '',
  'import org.junit.jupiter.api.Test;',
  '',
  'class FooTest extends BaseTest {',
  '    @Test',
  '    void t() {',
  '        Registry.setMode("x");',
  '        System.setProperty("a", "b");',
  '        Other.setLevel(3);',
  '    }',
  '}',
  '',
].join('\n');

describe('dropRestoredBySuperclass', () => {
  it('drops a change that an after-hook of a project superclass restores', () => {
    const files = {
      'src/test/java/shop/FooTest.java': TEST,
      'src/test/java/shop/BaseTest.java': [
        'package shop;',
        '',
        'abstract class BaseTest {',
        '    @AfterEach',
        '    void reset() {',
        '        Registry.setMode(null);',
        '        restoreProperties();',
        '    }',
        '',
        '    private void restoreProperties() {',
        '        System.clearProperty("a");',
        '    }',
        '}',
        '',
      ].join('\n'),
    };
    const file = 'src/test/java/shop/FooTest.java';

    expect(kept(files, [finding(file, 8), finding(file, 9), finding(file, 10)])).toEqual([
      `${file}:10`,
    ]);
  });

  it('follows a superclass through imports and a project reset method its hook calls', () => {
    const files = {
      'src/test/java/shop/FooTest.java': TEST.replace(
        'import org.junit.jupiter.api.Test;',
        'import org.junit.jupiter.api.Test;\nimport shop.support.*;',
      ),
      'src/test/java/shop/support/BaseTest.java': [
        'package shop.support;',
        '',
        'public abstract class BaseTest extends Root {',
        '}',
        '',
      ].join('\n'),
      'src/test/java/shop/support/Root.java': [
        'package shop.support;',
        '',
        'import shop.Main;',
        '',
        'public abstract class Root {',
        '    @After',
        '    public void onAfter() {',
        '        resetConfiguration();',
        '        Metrics.clearAll();',
        '    }',
        '',
        '    public static void resetConfiguration() {',
        '        Main.reset(SYSTEM_PROPERTIES);',
        '    }',
        '}',
        '',
      ].join('\n'),
      'src/main/java/shop/Main.java': [
        'package shop;',
        '',
        'public final class Main {',
        '    public static void reset(Properties properties) {',
        '        System.setProperties(properties);',
        '    }',
        '}',
        '',
      ].join('\n'),
    };
    const file = 'src/test/java/shop/FooTest.java';

    expect(kept(files, [finding(file, 9), finding(file, 10), finding(file, 11)])).toEqual([
      `${file}:9`,
      `${file}:11`,
    ]);
  });

  it('keeps the change when the superclass has no after-hook, only mock resets or no source', () => {
    const base = (body: string) =>
      ['package shop;', '', 'abstract class BaseTest {', body, '}', ''].join('\n');
    const file = 'src/test/java/shop/FooTest.java';
    const withBase = (body: string) => ({
      [file]: TEST,
      'src/test/java/shop/BaseTest.java': base(body),
    });

    expect(
      kept(withBase('    void helper() { Registry.setMode(null); }'), [finding(file, 8)]),
    ).toEqual([`${file}:8`]);
    expect(
      kept(withBase('    @AfterEach void after() { Mockito.reset(service); }'), [finding(file, 8)]),
    ).toEqual([`${file}:8`]);
    expect(kept({ [file]: TEST }, [finding(file, 8)])).toEqual([`${file}:8`]);
  });

  it('drops a static field write that an after-hook writes back', () => {
    const file = 'src/test/java/shop/FooTest.java';
    const files = {
      [file]: TEST.replace('Registry.setMode("x");', 'Registry.mode = "x";'),
      'src/test/java/shop/BaseTest.java': [
        'package shop;',
        '',
        'abstract class BaseTest {',
        '    @AfterEach',
        '    void after() {',
        '        Registry.mode = null;',
        '    }',
        '}',
        '',
      ].join('\n'),
    };

    expect(kept(files, [finding(file, 8), finding(file, 10)])).toEqual([`${file}:10`]);
  });

  it('stops following a superclass cycle', () => {
    const file = 'src/test/java/shop/FooTest.java';
    const files = {
      [file]: TEST,
      'src/test/java/shop/BaseTest.java':
        'package shop;\n\nabstract class BaseTest extends Loop {}\n',
      'src/test/java/shop/Loop.java': 'package shop;\n\nabstract class Loop extends BaseTest {}\n',
    };

    expect(kept(files, [finding(file, 8)])).toEqual([`${file}:8`]);
  });

  it('keeps findings it cannot trace to a static change in a readable project source', () => {
    const file = 'src/test/java/shop/FooTest.java';
    const files = {
      [file]: TEST,
      'src/test/java/shop/BaseTest.java': [
        'package shop;',
        '',
        'abstract class BaseTest {',
        '    @AfterEach void after() { Registry.setMode(null); }',
        '}',
        '',
      ].join('\n'),
    };
    const projectRoot = projectWith(files);
    const findings = [
      { tool: 'pmd', rule: RULE, path: file },
      finding(file, 99),
      finding(file, 6),
      finding('src/test/java/shop/MissingTest.java', 8),
      finding('../outside/FooTest.java', 8),
    ];

    expect(dropRestoredBySuperclass(findings, { projectRoot, roots: ROOTS })).toEqual(findings);
  });

  it('leaves other rules alone', () => {
    const file = 'src/test/java/shop/FooTest.java';

    expect(kept({ [file]: TEST }, [finding(file, 8, 'NetworkInTest')])).toEqual([`${file}:8`]);
  });

  it('follows a superclass that lies outside its package folder, and not a Kotlin one', () => {
    const base = [
      'package shop;',
      'abstract class BaseTest {',
      '    @AfterEach',
      '    void reset() {',
      '        Registry.setMode(null);',
      '    }',
      '}',
      '',
    ].join('\n');
    const file = 'src/test/java/shop/FooTest.java';

    expect(
      kept({ [file]: TEST, 'src/test/java/base/BaseTest.java': base }, [finding(file, 8)]),
    ).toEqual([]);
    expect(
      kept({ [file]: TEST, 'src/test/java/base/BaseTest.kt': base }, [finding(file, 8)]),
    ).toEqual([`${file}:8`]);
  });
});
