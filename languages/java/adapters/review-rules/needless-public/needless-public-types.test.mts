import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { module, summary, type Pair } from '../test-support/test-only-modules.mts';
import { readNeedlessPublicTypeFindings } from './needless-public-types.mts';

const MAIN = 'src/main/java';
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

type Shop = {
  readonly helper?: string;
  readonly user?: string;
  readonly extra?: Readonly<Record<string, string>>;
  readonly edges?: readonly Pair[];
  readonly testEdges?: readonly Pair[];
  readonly app?: string;
  readonly published?: boolean;
  readonly unseen?: boolean;
};

const HELPER = 'package shop.price;\n\npublic class Rounding {\n}\n';
const USER = `package shop.price;

public class Prices {
  private final Rounding rounding = new Rounding();
  public long net() {
    Rounding local = rounding;
    return 1;
  }
}
`;
const APP = `package shop;

import shop.price.Prices;

class App {
  public static void main(String[] args) {
    new Prices().net();
  }
}
`;

function reported(shop: Shop = {}): string[] {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-needless-public-'));
  roots.push(root);
  writeFiles(root, {
    [`${MAIN}/shop/App.java`]: shop.app ?? APP,
    [`${MAIN}/shop/price/Rounding.java`]: shop.helper ?? HELPER,
    [`${MAIN}/shop/price/Prices.java`]: shop.user ?? USER,
    ...shop.extra,
  });
  const project = module(root, '', {
    classes: ['shop.App', 'shop.price.Prices', 'shop.price.Rounding'],
    main: [
      ['shop.price.Prices', 'shop.price.Rounding'],
      ['shop.App', 'shop.price.Prices'],
      ...(shop.edges ?? []),
    ],
    tests: shop.testEdges ?? [],
    traits: shop.published === true ? ['published'] : [],
  });
  return summary(
    readNeedlessPublicTypeFindings(root, {
      projects: [project],
      unseenModules: shop.unseen === true,
    }),
  );
}

const FOUND = [`${MAIN}/shop/price/Rounding.java:3 class:shop.price.Rounding`];

function helper(header: string, before = ''): string {
  return `package shop.price;\n${before}\n${header} {\n}\n`;
}

describe('needless public types', () => {
  it('reports a public type only its own package uses', () => {
    expect(reported()).toEqual(FOUND);
  });

  it('reports it beside a public type without a package', () => {
    expect(reported({ extra: { [`${MAIN}/Start.java`]: 'public class Start {\n}\n' } })).toEqual(
      FOUND,
    );
  });

  it('reports one with a JDK supertype', () => {
    expect(reported({ helper: helper('public class Rounding implements Runnable') })).toEqual(
      FOUND,
    );
  });

  it('reports a serialized type that pins its version', () => {
    const versioned =
      'package shop.price;\nimport java.io.Serializable;\npublic class Rounding implements Serializable {\n  private static final long serialVersionUID = 1L;\n}\n';
    expect(reported({ helper: versioned }).length).toBe(1);
  });

  it.each([
    ['another package uses its bytecode', { edges: [['shop.App', 'shop.price.Rounding']] }],
    ['the module is published', { published: true }],
    [
      'a test of another package uses its bytecode',
      { testEdges: [['other.T', 'shop.price.Rounding']] },
    ],
    ['no source has a main method', { app: 'package shop;\nclass App {}\n' }],
    [
      'it has its own main method',
      {
        helper: helper('public class Rounding').replace(
          '{\n}',
          '{\n  static void main(String[] a) {}\n}',
        ),
      },
    ],
    [
      'a scan finds it by supertype',
      {
        helper: helper('public class Rounding implements Runnable'),
        extra: {
          [`${MAIN}/shop/Till.java`]:
            'package shop;\nclass Till { Object o = ServiceLoader.load(Runnable.class); }\n',
        },
      },
    ],
    [
      'Kotlin code is in its package',
      { extra: { 'src/main/kotlin/shop/price/Api.kt': 'package shop.price\nclass Api\n' } },
    ],
    [
      'a source set outside main and test names it',
      {
        extra: {
          'src/jmh/java/bench/B.java': 'package bench;\nimport shop.price.Rounding;\nclass B {}\n',
        },
      },
    ],
    [
      'a Groovy source names it',
      { extra: { 'src/it/groovy/T.groovy': 'package it\nimport shop.price.Rounding\n' } },
    ],
    [
      'it is serialized without a version',
      {
        helper: helper(
          'public class Rounding implements Serializable',
          'import java.io.Serializable;',
        ),
      },
    ],
    [
      'a string holds its package name',
      {
        extra: {
          [`${MAIN}/shop/Jobs.java`]: 'package shop;\nclass Jobs { String p = "shop.price."; }\n',
        },
      },
    ],
    [
      'a wildcard library import could supply the supertype',
      { helper: helper('public class Rounding implements Callable', 'import org.lib.*;') },
    ],

    ['part of the build is unseen', { unseen: true }],
    ['it is annotated', { helper: helper('public class Rounding', '@Audited') }],
    ['a framework supertype', { helper: helper('public class Rounding extends HttpServlet') }],
    [
      'a public signature of a used type names it',
      {
        user: USER.replace(
          'public long net()',
          'public Rounding how() { return null; }\n  public long net()',
        ),
      },
    ],
    [
      'its getters may be read by reflection',
      {
        helper: helper('public class Rounding', '').replace(
          '{\n}',
          '{\n  public String getName() { return ""; }\n}',
        ),
      },
    ],
    [
      'it has a public field',
      {
        helper: 'package shop.price;\npublic class Rounding {\n  public final int scale = 2;\n}\n',
      },
    ],
    ['it is a record', { helper: 'package shop.price;\npublic record Rounding(int scale) {\n}\n' }],
    [
      'an annotated type names it in a public signature',
      {
        extra: {
          [`${MAIN}/shop/price/Screen.java`]:
            'package shop.price;\n@Controller\nclass Screen {\n  public void show(Rounding how) {}\n}\n',
        },
      },
    ],
    [
      'another package imports a constant of it',
      {
        extra: {
          [`${MAIN}/shop/Till.java`]:
            'package shop;\nimport static shop.price.Rounding.SCALE;\nclass Till {}\n',
        },
      },
    ],
    [
      'a test of another package names it through a wildcard',
      {
        extra: {
          'src/test/java/other/T.java':
            'package other;\nimport shop.price.*;\nclass T { int s = Rounding.SCALE; }\n',
        },
      },
    ],
    [
      'a resource names it',
      { extra: { 'src/main/resources/beans.xml': '<bean class="shop.price.Rounding"/>\n' } },
    ],
    [
      'a string names it',
      {
        extra: {
          [`${MAIN}/shop/Till.java`]:
            'package shop;\nclass Till { String s = "shop.price.Rounding"; }\n',
        },
      },
    ],
    [
      'its class literal is handed out',
      {
        extra: {
          [`${MAIN}/shop/price/Load.java`]:
            'package shop.price;\nclass Load { Object o = Rounding.class; }\n',
        },
      },
    ],
    [
      'its package is exported',
      { extra: { [`${MAIN}/module-info.java`]: 'module shop {\n  exports shop.price;\n}\n' } },
    ],
  ] satisfies readonly [string, Shop][])('is silent when %s', (_, shop) => {
    expect(reported(shop)).toEqual([]);
  });
});
