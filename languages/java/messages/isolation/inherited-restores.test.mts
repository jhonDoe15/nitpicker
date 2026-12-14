import { describe, expect, it } from 'vitest';
import { dropRestoredBySuperclass } from './inherited-restores.mts';
import { temporaryProjectMaker } from '../../__tests__/temporary-roots.mts';

const ROOTS = ['src/test/java', 'src/main/java'];
const RULE = 'GlobalStateLeakInTest';

const projectWith = temporaryProjectMaker('nitpicker-inherited-restores-');

function finding(file: string, line: number, rule = RULE) {
  return { tool: 'pmd', rule, path: file, location: { line } };
}

function kept(files: Record<string, string>, findings: ReturnType<typeof finding>[]): string[] {
  const projectRoot = projectWith(files);
  return dropRestoredBySuperclass(findings, { projectRoot, roots: ROOTS }).map(
    ({ path: file, location }) => `${file}:${location.line}`,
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

  it('leaves other rules alone', () => {
    const file = 'src/test/java/shop/FooTest.java';

    expect(kept({ [file]: TEST }, [finding(file, 8, 'NetworkInTest')])).toEqual([`${file}:8`]);
  });
});
