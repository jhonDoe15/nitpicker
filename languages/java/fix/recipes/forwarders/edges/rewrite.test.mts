import { describe, expect, it } from 'vitest';
import {
  CALLER,
  FACADE,
  SHIM_RULE,
  STRINGS,
  TARGET,
  WRAPPER,
  facade,
  run,
} from './test-support/edge-sources.mts';
import { staticForwardingWrapperRecipe } from '../forwarder-recipes.mts';

const ALPHA = 'src/main/java/alpha/Strings.java';
const PAGE = `package web;

import shop.Facade;

class Page {
  String show() {
    return Facade.trim("a");
  }
}
`;

describe('rewriting the callers of a forwarding wrapper', () => {
  it('works in the default package', () => {
    const bare = (source: string) => source.replace('package shop;\n\n', '');
    const page = bare(PAGE.replace('package web;\n\nimport shop.Facade;', ''));
    const result = run({
      'src/main/java/Strings.java': bare(TARGET),
      'src/main/java/Facade.java': bare(facade(WRAPPER)),
      'src/main/java/Page.java': page,
    });

    expect(result.read('src/main/java/Page.java')).toBe(
      page.replace('Facade.trim', 'Strings.trim'),
    );
    expect(result.read('src/main/java/Facade.java')).toBe(bare(facade('')));
  });

  it('replaces the import of the wrapper class with that of the target in one edit', () => {
    const target = TARGET.replace('package shop;', 'package alpha;').replace(
      'final class Strings {\n  static',
      'public final class Strings {\n  public static',
    );
    const wrapper = `package shop;\n\nimport alpha.Strings;\n\nfinal class Facade {\n${WRAPPER}}\n`;
    const result = run({ [ALPHA]: target, [FACADE]: wrapper, [CALLER]: PAGE });

    expect(result.read(CALLER)).toBe(
      PAGE.replace('import shop.Facade;', 'import alpha.Strings;').replace(
        'Facade.trim',
        'Strings.trim',
      ),
    );
    expect(result.read(FACADE)).not.toContain('alpha');
    expect(result.read(FACADE)).not.toContain('trim');
  });

  it('reaches the static method of a public interface from another package', () => {
    const target = TARGET.replace('final class', 'public interface');
    const result = run({ [STRINGS]: target, [FACADE]: facade(WRAPPER), [CALLER]: PAGE });

    expect(result.read(CALLER)).toBe(
      PAGE.replace('import shop.Facade;', 'import shop.Strings;').replace(
        'Facade.trim',
        'Strings.trim',
      ),
    );
  });

  it('accepts a wrapper and a target without any reference type', () => {
    const member = '  static int twice(int n) {\n    return Strings.twice(n);\n  }\n';
    const target = TARGET.replace('static String trim(String text)', 'static int twice(int n)');
    const result = run({ [STRINGS]: target, [FACADE]: facade(member) });

    expect(result.read(FACADE)).toBe(facade(''));
  });

  it('keeps the edits of two wrappers that one caller uses side by side', () => {
    const target = TARGET.replace(
      '  }\n}\n',
      '  }\n\n  static String pad(String text) {\n    return text;\n  }\n}\n',
    );
    const pad = '\n  static String pad(String text) {\n    return Strings.pad(text);\n  }\n';
    const caller = 'src/main/java/shop/Page.java';
    const page =
      'package shop;\n\nclass Page {\n  String a = Facade.trim("a") + Facade.pad("b");\n}\n';
    const result = run({
      [STRINGS]: target,
      [FACADE]: facade(`${WRAPPER}\n  int size;\n${pad}`),
      [caller]: page,
    });

    expect(result.read(caller)).toBe(page.replaceAll('Facade.', 'Strings.'));
    expect(result.read(FACADE)).toBe(facade('  int size;\n'));
  });

  it('works for a wrapper of a record, which nothing can inherit', () => {
    const wrapper = facade(WRAPPER).replace('final class Facade', 'record Facade()');
    const result = run({ [STRINGS]: TARGET, [FACADE]: wrapper });

    expect(result.read(FACADE)).toBe('package shop;\n\nrecord Facade() {\n}\n');
  });

  it('compares a type both files import by its full name', () => {
    const imported = (source: string) =>
      source
        .replace('package shop;\n', 'package shop;\n\nimport java.util.List;\n')
        .replaceAll('String text', 'List<String> text')
        .replaceAll('static String', 'static List<String>');
    const result = run({ [STRINGS]: imported(TARGET), [FACADE]: imported(facade(WRAPPER)) });

    expect(result.notes).toEqual([]);
    expect(result.read(FACADE)).not.toContain('trim');
  });

  it('plans nothing without a project to read', () => {
    const plan = staticForwardingWrapperRecipe.plan({
      files: [],
      inputs: {},
    });

    expect(plan).toEqual({ fixes: [] });
  });

  it('applies two wrappers whose new imports land on the same spot one after the other', () => {
    const target = TARGET.replace('final class', 'public interface').replace(
      '  }\n}\n',
      '  }\n\n  static String pad(String text) {\n    return text;\n  }\n}\n',
    );
    const pad = '\n  static String pad(String text) {\n    return Strings.pad(text);\n  }\n';
    const caller = PAGE.replace('Facade.trim("a")', 'Facade.trim("a") + Facade.pad("b")');
    const result = run({ [STRINGS]: target, [FACADE]: facade(WRAPPER + pad), [CALLER]: caller });

    expect(result.read(CALLER)).toBe(
      PAGE.replace('import shop.Facade;', 'import shop.Strings;').replace(
        'Facade.trim("a")',
        'Strings.trim("a") + Strings.pad("b")',
      ),
    );
    expect(result.read(FACADE)).toBe(facade(''));
  });
});

describe('a compatibility shim whose replacement is private', () => {
  const NAMES = 'src/main/java/shop/Names.java';
  const names = `package shop;

final class Names {
  String run() {
    return legacy("a");
  }

  @Deprecated
  static String legacy(String text) {
    return format(text);
  }

  private static String format(String text) {
    return text;
  }
}
`;

  it('moves the callers inside its class', () => {
    const result = run({ [NAMES]: names }, SHIM_RULE);

    const shim =
      '  @Deprecated\n  static String legacy(String text) {\n    return format(text);\n  }\n\n';
    expect(result.read(NAMES)).toBe(names.replace('legacy("a")', 'format("a")').replace(shim, ''));
  });

  it('stays when another class calls it', () => {
    const caller = 'src/main/java/shop/Caller.java';
    const result = run(
      {
        [NAMES]: names,
        [caller]: 'package shop;\n\nclass Caller {\n  String a = Names.legacy("a");\n}\n',
      },
      SHIM_RULE,
    );

    expect(result.notes).toEqual([`${caller} cannot reach the target format`]);
    expect(result.read(NAMES)).toBe(names);
  });
});
