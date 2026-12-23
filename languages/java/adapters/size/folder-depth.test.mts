import { describe, expect, it } from 'vitest';
import { javaFolderDepthFindings } from './folder-depth.mts';

const source = (packagePath: string, name = 'A.java') => ({
  path: `src/main/java/${packagePath}/${name}`,
  packagePath,
  kind: 'source',
});
const findings = (
  entries: ReturnType<typeof source>[],
  options: {
    readonly thresholds?: unknown;
    readonly exceptions?: unknown;
    readonly rootEntries?: ReturnType<typeof source>[];
  } = {},
) => javaFolderDepthFindings(entries, { analyzerName: 'structure', ...options });

describe('Java folder depth', () => {
  it('allows 4 package levels below the root package, the packages all the code shares', () => {
    const shop = 'com/example/shop';
    expect(findings([source(shop), source(`${shop}/a/b/c/d`), source(`${shop}/other`)])).toEqual(
      [],
    );
    const [finding] = findings([source(shop), source(`${shop}/a/b/c/d/e`)]);
    expect({ rule: finding?.rule, path: finding?.path, identity: finding?.identity }).toEqual({
      rule: 'folder-depth-limit',
      path: 'src/main/java/com/example/shop/a/b/c/d/e',
      identity: 'folder-depth:source:5',
    });
    expect(finding?.message).toBe(
      'Package is 5 levels below the root package (limit 4). Keep packages at most 4 levels below the root package: group by responsibility instead of nesting. If this is intended, add {"rule":"folder-depth-limit","paths":["src/main/java/com/example/shop/a/b/c/d/e/**"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('keeps generated sources out of the root package and the depth of hand-written packages', () => {
    const shop = 'com/acme/app';
    const hand = Array.from({ length: 7 }, (_, index) => source(`${shop}/x/y/z/w${String(index)}`));
    const generated = Array.from({ length: 3 }, (_, index) => ({
      path: `app/build/generated/sources/annotationProcessor/java/main/org/gen/proto${String(index)}/A.java`,
      packagePath: `org/gen/proto${String(index)}`,
      kind: 'source',
    }));
    expect(findings([...hand, ...generated])).toEqual(findings(hand));
    expect(findings(hand)).toEqual([]);
  });

  it('takes the root from the listed files when the list of root files is empty', () => {
    expect(findings([source('com/example/shop/orders/a/b/c/d/e')], { rootEntries: [] })).toEqual(
      [],
    );
  });

  it('takes the root from every file, so a single deep package is its own root', () => {
    expect(findings([source('com/example/shop/orders/a/b/c/d/e')])).toEqual([]);
    expect(findings([source('x/a/b/c/d/e'), source('y')])).toHaveLength(1);
  });

  it('lets default-package files and module and package descriptors leave the root alone', () => {
    const shop = 'com/example/shop';
    const legacy = [source(shop), source(`${shop}/a/b/c/d`)];
    expect(findings([...legacy, source('', 'Main.java')])).toEqual([]);
    expect(findings([...legacy, source('', 'module-info.java')])).toEqual([]);
    expect(findings([...legacy, source('com/example', 'package-info.java')])).toEqual([]);
    expect(findings([source('', 'Main.java'), source('a/b/c/d/e')])).toEqual([]);
  });

  it('takes the limit from thresholds and lifts the rule for the paths an exception names', () => {
    const entries = [source('r'), source('r/a/b')];
    expect(findings(entries, { thresholds: { folderDepth: 1 } })).toHaveLength(1);
    expect(findings(entries, { thresholds: { folderDepth: 2 } })).toEqual([]);
    expect(
      findings(entries, {
        thresholds: { folderDepth: 1 },
        exceptions: [{ rule: 'folder-depth-limit', paths: ['src/main/java/r/a/**'] }],
      }),
    ).toEqual([]);
  });

  it('keeps the root of the base when the branch adds a package outside it', () => {
    const shop = 'com/example/shop';
    const base = [source(shop), source(`${shop}/a/b/c/d`)];
    const head = [...base, source('db/migration')];
    expect(findings(head).map(({ path: found }) => found)).toEqual([
      'src/main/java/com/example/shop/a/b/c/d',
    ]);
    expect(findings(head, { rootEntries: base })).toEqual([]);
    expect(findings([...head, source('db/migration/a/b/c/d')], { rootEntries: base })).toHaveLength(
      1,
    );
  });

  it('still counts every level below the prefix the main tree shares, however its files spread', () => {
    const deep = Array.from({ length: 4 }, (_, index) =>
      source(`com/acme/impl/a/b/c/d/e`, `A${String(index)}.java`),
    );
    expect(findings([...deep, source('com/acme/util')])).toHaveLength(1);
  });

  it('leaves out a stray top-level package when choosing the root', () => {
    const app = 'org/example/app';
    const real = ['web', 'service', 'store', 'model'].map((part) => source(`${app}/${part}/a/b/c`));
    expect(findings([...real, source('sample')])).toEqual([]);
    expect(findings([...real, source('sample'), source(`${app}/web/a/b/c/d`)])).toHaveLength(1);
  });

  it('measures a package outside the root from the part it shares with the root', () => {
    const app = 'org/example/app';
    const real = ['web', 'service', 'store', 'model'].map((part) => source(`${app}/${part}`));
    expect(findings([...real, source('org/example/tools/a/b/c')])).toEqual([]);
    expect(findings([...real, source('org/example/tools/a/b/c/d')])).toHaveLength(1);
  });

  it('keeps the shared prefix when no package holds three quarters of the files', () => {
    const shop = 'com/acme';
    const files = [source(`${shop}/billing/a/b/c`), source(`${shop}/shipping/x`)];
    expect(findings([...files, source(`${shop}/billing/y`)])).toEqual([]);
    expect(findings([...files, source(`${shop}/billing/a/b/c/d`)])).toHaveLength(1);
  });

  it('takes the root of each build module from that module alone', () => {
    const inModule = (module: string, packagePath: string) => ({
      ...source(packagePath),
      path: `${module}/src/main/java/${packagePath}/A.java`,
    });
    const poller = 'org/example/widgets/cloud/boot/worker/poller';
    const modules = [inModule('a', poller), inModule('b', 'org/example/gauges/probe')];
    expect(findings(modules)).toEqual([]);
    const nested = [...modules, inModule('a', `${poller}/a/b/c/d/e`)];
    expect(findings(nested).map(({ path: found }) => found)).toEqual([
      `a/src/main/java/${poller}/a/b/c/d/e`,
    ]);
    expect(findings(nested, { rootEntries: modules })).toHaveLength(1);
    expect(findings(nested, { rootEntries: [inModule('b', 'org/example')] })).toHaveLength(1);
  });

  it('has nothing to check without code', () => {
    expect(findings([])).toEqual([]);
  });
});
