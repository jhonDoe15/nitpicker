import { cpSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { realpathSync } from 'node:fs';
import { rmSync, utimesSync, writeFileSync } from 'node:fs';
import { chmodSync, statSync } from 'node:fs';
import path from 'node:path';
import { setTimeout } from 'node:timers/promises';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { mavenModule } from '../../test-support/maven-module.mts';
import { placeBuiltOutputs } from './built-outputs.mts';

const MAIN = 'src/main/java/shop';
const TEST = 'src/test/java/shop';
const STATUS = 'target/maven-status/maven-compiler-plugin';
const SOURCE_TIME = 1000;
const BUILD_TIME = 4_000_000_000;

const temporary = temporaryRootMaker('nitpicker-built-');

function put(file: string, text: string, time = SOURCE_TIME): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
  utimesSync(file, time, time);
}

type CompileRecord = {
  readonly set: string;
  readonly output: string;
  readonly inputs: readonly string[];
  readonly classes: readonly string[];
};

function record(live: string, compile: CompileRecord, time = BUILD_TIME): void {
  const { set, output, inputs, classes } = compile;
  const status = path.join(live, STATUS, set);
  for (const name of classes) {
    put(path.join(live, output, name), 'class', time);
  }
  put(path.join(status, 'inputFiles.lst'), `${inputs.join('\n')}\n`, time);
  put(path.join(status, 'createdFiles.lst'), `${classes.join('\n')}\n`, time);
}

function mainCompile(live: string): CompileRecord {
  return {
    set: 'compile/default-compile',
    output: 'target/classes',
    inputs: [
      path.join(live, MAIN, 'Shop.java'),
      path.join(live, MAIN, 'package-info.java'),
      path.join(live, 'target/generated-sources/annotations/shop/Made.java'),
    ],
    classes: ['shop/Shop.class', 'shop/Made.class'],
  };
}

function testCompile(live: string): CompileRecord {
  return {
    set: 'testCompile/default-testCompile',
    output: 'target/test-classes',
    inputs: [path.join(live, TEST, 'ShopTest.java')],
    classes: ['shop/ShopTest.class'],
  };
}

function project() {
  const root = realpathSync(temporary());
  const checkout = path.join(root, 'checkout');
  const live = path.join(root, 'live');
  for (const side of [checkout, live]) {
    put(path.join(side, 'pom.xml'), '<project/>');
    put(path.join(side, '.mvn/maven.config'), '-q');
    put(path.join(side, MAIN, 'Shop.java'), 'class Shop {}');
    put(path.join(side, MAIN, 'package-info.java'), 'package shop;');
    put(path.join(side, TEST, 'ShopTest.java'), 'class ShopTest {}');
  }
  record(live, mainCompile(live));
  record(live, testCompile(live));
  put(path.join(live, 'target/classes/META-INF/services.txt'), 'x', BUILD_TIME);
  put(path.join(live, 'target/classes/shop/Removed.class'), 'old', BUILD_TIME);
  const annotations = path.join(live, 'target/generated-sources/annotations/shop');
  put(path.join(annotations, 'Made.java'), 'class Made {}', BUILD_TIME);
  put(path.join(annotations, 'Left.java'), 'class Left {}', BUILD_TIME);
  for (const side of [checkout, live]) {
    put(path.join(side, 'src/main/resources/app.properties'), 'a=1');
  }
  const module = mavenModule({
    basedir: checkout,
    sourceRoots: [
      path.join(checkout, 'src/main/java'),
      path.join(checkout, 'target/generated-sources/annotations'),
    ],
    resourceRoots: [path.join(checkout, 'src/main/resources')],
    testSourceRoots: [path.join(checkout, 'src/test/java'), path.join(checkout, 'src/it/java')],
  });
  const parent = mavenModule({
    basedir: checkout,
    packaging: 'pom',
    buildDirectory: path.join(checkout, 'parent-target'),
  });
  return { checkout, live, reactor: [parent, module] };
}

type Project = ReturnType<typeof project>;

const PLACED: Readonly<Record<string, unknown>> = { discard: expect.any(Function) };

const STALE: readonly (readonly [string, (made: Project) => void])[] = [
  [
    'an edited source',
    ({ checkout }) => {
      put(path.join(checkout, MAIN, 'Shop.java'), 'edited');
    },
  ],
  [
    'a source touched after the compile',
    ({ live }) => {
      put(path.join(live, MAIN, 'Shop.java'), 'class Shop {}', BUILD_TIME + 1);
    },
  ],
  [
    'a new source',
    ({ checkout, live }) => {
      put(path.join(checkout, MAIN, 'Cart.java'), 'class Cart {}');
      put(path.join(live, MAIN, 'Cart.java'), 'class Cart {}');
    },
  ],
  [
    'a removed source',
    ({ checkout }) => {
      rmSync(path.join(checkout, TEST, 'ShopTest.java'));
    },
  ],
  [
    'a source only in the checkout',
    ({ live }) => {
      rmSync(path.join(live, MAIN, 'Shop.java'));
    },
  ],
  [
    'a changed pom',
    ({ checkout }) => {
      put(path.join(checkout, 'pom.xml'), '<project> </project>');
    },
  ],
  [
    'changed Maven settings',
    ({ checkout }) => {
      put(path.join(checkout, '.mvn/maven.config'), '-X');
    },
  ],
  [
    'no compile record',
    ({ live }) => {
      rmSync(path.join(live, STATUS), { recursive: true, force: true });
    },
  ],
  [
    'no input list',
    ({ live }) => {
      rmSync(path.join(live, STATUS, 'compile/default-compile/inputFiles.lst'));
    },
  ],
  [
    'a missing class',
    ({ live }) => {
      rmSync(path.join(live, 'target/classes/shop/Shop.class'));
    },
  ],
  [
    'a source replaced after the compile',
    ({ live }) => {
      record(live, mainCompile(live), SOURCE_TIME);
    },
  ],
  [
    'a resource removed since the compile',
    ({ live }) => {
      utimesSync(path.join(live, 'src/main/resources'), BUILD_TIME + 1, BUILD_TIME + 1);
    },
  ],
  [
    'another compile execution',
    ({ live }) => {
      put(path.join(live, STATUS, 'compile/extra/createdFiles.lst'), '');
    },
  ],
  [
    'sources from another generator',
    ({ live }) => {
      put(path.join(live, 'target/generated-sources/templates/V.java'), 'class V {}');
    },
  ],
  [
    'a changed file outside the sources',
    ({ checkout, live }) => {
      for (const side of [checkout, live]) {
        put(path.join(side, 'parent/pom.xml'), '<project/>', BUILD_TIME + 1);
      }
    },
  ],
  [
    'an input made by another generator',
    ({ live }) => {
      const compile = mainCompile(live);
      const made = path.join(live, 'target/filtered/shop/Price.java');
      record(live, { ...compile, inputs: [...compile.inputs, made] });
    },
  ],
  [
    'a class changed after the record',
    ({ live }) => {
      put(path.join(live, 'target/classes/shop/Shop.class'), 'other', BUILD_TIME + 1);
    },
  ],
  [
    'a folder that lost a file since the compile',
    ({ checkout, live }) => {
      for (const side of [checkout, live]) {
        put(path.join(side, 'config/kept.txt'), '');
      }
      utimesSync(path.join(live, 'config'), BUILD_TIME + 1, BUILD_TIME + 1);
    },
  ],
  [
    'a file only in the checkout',
    ({ checkout }) => {
      put(path.join(checkout, 'lombok.config'), '');
    },
  ],
  [
    'a class listed outside the output folder',
    ({ live }) => {
      const compile = mainCompile(live);
      record(live, { ...compile, classes: [...compile.classes, '../Elsewhere.class'] });
    },
  ],
  [
    'a list naming another source',
    ({ live }) => {
      const compile = mainCompile(live);
      const [, ...rest] = compile.inputs;
      record(live, { ...compile, inputs: [path.join(live, MAIN, 'Other.java'), ...rest] });
    },
  ],
  [
    'a source without a listed class',
    ({ live }) => {
      put(path.join(live, STATUS, 'compile/default-compile/createdFiles.lst'), '');
    },
  ],
  [
    'main sources compiled again after the tests',
    ({ checkout, live }) => {
      for (const side of [checkout, live]) {
        put(path.join(side, MAIN, 'Shop.java'), 'class Shop { int size; }', BUILD_TIME + 1);
      }
      record(live, mainCompile(live), BUILD_TIME + 2);
    },
  ],
  [
    'every main source removed since the compile',
    ({ checkout, live }) => {
      for (const side of [checkout, live]) {
        rmSync(path.join(side, MAIN), { recursive: true });
      }
    },
  ],
  [
    'outputs already in the checkout',
    ({ checkout }) => {
      put(path.join(checkout, 'target/classes/a'), '');
    },
  ],
];

describe('placeBuiltOutputs', () => {
  it('copies only what the last compile made, and takes it out again', () => {
    const { checkout, live, reactor } = project();
    put(path.join(checkout, 'target/nitpicker/notes.txt'), '');

    const placed = placeBuiltOutputs({ checkout, live, reactor });

    const present = (name: string) => existsSync(path.join(checkout, 'target', name));
    expect(
      [
        'classes/shop/Shop.class',
        'test-classes/shop/ShopTest.class',
        'classes/META-INF/services.txt',
        'generated-sources/annotations/shop/Made.java',
        'classes/shop/Removed.class',
        'generated-sources/annotations/shop/Left.java',
      ].map(present),
    ).toEqual([true, true, true, true, false, false]);

    placed?.discard();

    expect(['classes', 'generated-sources', 'nitpicker'].map(present)).toEqual([
      false,
      false,
      true,
    ]);
  });

  it.each(STALE)('copies nothing for %s', (_name, change) => {
    const made = project();
    change(made);

    expect(placeBuiltOutputs(made)).toBeUndefined();
    expect(existsSync(path.join(made.checkout, 'target/classes/shop'))).toBe(false);
  });

  it('copies nothing for Kotlin modules, outputs outside the checkout or no sources', () => {
    const made = project();
    const [, module] = made.reactor;
    const roots = { sourceRoots: [], testSourceRoots: [] };
    const none = { jdkToolchain: undefined, allOpen: { annotations: [], presets: [] } };
    const kotlin = mavenModule({ ...module, kotlin: { ...none, ...roots } });
    const outside = mavenModule({ ...module, buildDirectory: path.join(made.live, 'out') });

    const empty = mavenModule({ basedir: made.checkout });

    expect(
      [[kotlin], [outside], [empty]].map((reactor) => placeBuiltOutputs({ ...made, reactor })),
    ).toEqual([undefined, undefined, undefined]);
  });

  it('copies nothing when a module it uses was compiled after it', () => {
    const made = project();
    const [, module] = made.reactor;
    const used = path.join(made.checkout, 'used');
    for (const side of [made.checkout, made.live]) {
      put(path.join(side, 'used', MAIN, 'Used.java'), 'class Used {}');
    }
    record(
      path.join(made.live, 'used'),
      {
        set: 'compile/default-compile',
        output: 'target/classes',
        inputs: [path.join(made.live, 'used', MAIN, 'Used.java')],
        classes: ['shop/Used.class'],
      },
      BUILD_TIME + 1,
    );
    const upstream = mavenModule({
      basedir: used,
      coordinates: 'demo:used:1',
      sourceRoots: [path.join(used, 'src/main/java')],
    });
    const middle = mavenModule({
      basedir: made.checkout,
      packaging: 'pom',
      coordinates: 'demo:middle:1',
      requires: ['demo:used:1'],
    });
    const user = mavenModule({ ...module, requires: ['demo:middle:1'] });

    expect(placeBuiltOutputs({ ...made, reactor: [upstream, middle, user] })).toBeUndefined();
    expect(placeBuiltOutputs({ ...made, reactor: [upstream, user] })).toEqual(PLACED);
  });

  it('recreates a generated source folder that the compile left empty', () => {
    const made = project();
    const empty = 'target/generated-test-sources/test-annotations';
    mkdirSync(path.join(made.live, empty), { recursive: true });

    placeBuiltOutputs(made);

    expect(existsSync(path.join(made.checkout, empty))).toBe(true);
  });

  it('reuses a build folder of another name beside the report folder', () => {
    const made = project();
    const [, module] = made.reactor;
    put(path.join(made.checkout, 'target/nitpicker/notes.txt'), '');
    const built = path.join(made.live, 'out');
    cpSync(path.join(made.live, 'target'), built, { recursive: true, preserveTimestamps: true });
    const inputs = path.join(built, 'maven-status/maven-compiler-plugin/compile');
    const list = path.join(inputs, 'default-compile/inputFiles.lst');
    put(list, readFileSync(list, 'utf8').replace('target/generated', 'out/generated'), BUILD_TIME);
    const out = path.join(made.checkout, 'out');
    const moved = mavenModule({
      ...module,
      buildDirectory: out,
      outputDirectory: path.join(out, 'classes'),
      testOutputDirectory: path.join(out, 'test-classes'),
    });

    expect(placeBuiltOutputs({ ...made, reactor: [moved] })).toEqual(PLACED);
  });

  it('reuses a module whose own folder changed after an earlier module was compiled', () => {
    const made = project();
    const [, module] = made.reactor;
    const nested = path.join(made.checkout, 'later');
    for (const side of [made.checkout, made.live]) {
      put(path.join(side, 'later', MAIN, 'Later.java'), 'class Later {}');
    }
    record(
      path.join(made.live, 'later'),
      {
        set: 'compile/default-compile',
        output: 'target/classes',
        inputs: [path.join(made.live, 'later', MAIN, 'Later.java')],
        classes: ['shop/Later.class'],
      },
      BUILD_TIME + 10,
    );
    utimesSync(path.join(made.live, 'later'), BUILD_TIME + 5, BUILD_TIME + 5);
    const later = mavenModule({
      basedir: nested,
      coordinates: 'demo:later:1',
      sourceRoots: [path.join(nested, 'src/main/java')],
    });

    expect(placeBuiltOutputs({ ...made, reactor: [mavenModule(module), later] })).toEqual(PLACED);
  });

  it('judges files that belong to no module by the oldest compile', () => {
    const made = project();
    const nested = path.join(made.checkout, 'later');
    for (const side of [made.checkout, made.live]) {
      put(path.join(side, 'later', MAIN, 'Later.java'), 'class Later {}');
    }
    record(path.join(made.live, 'later'), {
      set: 'compile/default-compile',
      output: 'target/classes',
      inputs: [path.join(made.live, 'later', MAIN, 'Later.java')],
      classes: ['shop/Later.class'],
    });
    const later = mavenModule({
      basedir: nested,
      sourceRoots: [path.join(nested, 'src/main/java')],
    });

    expect(placeBuiltOutputs({ ...made, reactor: [later] })).toEqual(PLACED);
  });

  it('copies nothing for a source whose metadata changed after the compile', async () => {
    const made = project();
    const probe = path.join(made.live, 'target/probe');
    put(probe, '');
    const compiledAt = statSync(probe).ctimeMs / 1000 + 0.001;
    await setTimeout(50);
    record(made.live, mainCompile(made.live), compiledAt);
    record(made.live, testCompile(made.live), compiledAt);

    const placed = placeBuiltOutputs(made);
    expect(placed).toEqual(PLACED);
    placed?.discard();
    await setTimeout(50);
    chmodSync(path.join(made.live, MAIN, 'Shop.java'), 0o600);

    expect(placeBuiltOutputs(made)).toBeUndefined();
  });

  it('takes out a copy that could not be finished', () => {
    const made = project();
    put(path.join(made.checkout, 'target'), '');

    expect(placeBuiltOutputs(made)).toBeUndefined();
  });
});
