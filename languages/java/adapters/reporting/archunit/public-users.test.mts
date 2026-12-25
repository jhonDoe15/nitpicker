import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { ingestArchunit } from '../../../ingest/archunit.mts';
import { publicUserFinder } from './public-users.mts';

const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java/shop';
const STORE = 'shop.stock.internal.StockStore';
const STATED = "no classes should reach into another feature's internal package";

function fileOf(className: string): string {
  return `src/main/java/${className.replaceAll('.', '/')}.java`;
}

function projectWith(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-public-users-');
  writeFiles(root, {
    [`${MAIN}/stock/internal/StockStore.java`]: 'class StockStore {}\n',
    ...files,
  });
  return root;
}

function finderFor(files: Readonly<Record<string, string>>) {
  return publicUserFinder(projectWith(files), fileOf);
}

function messageFor(caller: string, files?: Readonly<Record<string, string>>): string | undefined {
  const text = [
    `Rule '${STATED}, because its public classes are the way in' was violated (1 times):`,
    `Method &lt;${caller}.run()&gt; calls method &lt;${STORE}.reserve(int)&gt; in (Orders.java:12)`,
  ].join('&#10;');
  const xml = `<testsuite name="shop.ArchTest"><testcase name="internals" classname="shop.ArchTest"><failure message="${text}"/></testcase></testsuite>`;
  const { findings } = ingestArchunit(xml, {
    resolvePath: fileOf,
    ...(files === undefined ? {} : { publicUser: finderFor(files) }),
  });
  return findings[0]?.message;
}

const SERVICE = {
  [`${MAIN}/stock/StockService.java`]:
    'public class StockService {\n  StockStore s;\n  public int left(int id) { return 1; }\n}\n',
};

describe('publicUserFinder', () => {
  it('names the public class above an internal one that already uses it', () => {
    expect(finderFor(SERVICE)(STORE)).toBe('shop.stock.StockService');
  });

  it('takes a Kotlin class, which is public without saying so', () => {
    const files = {
      [`${MAIN}/stock/Stock.kt`]:
        'class Stock(private val store: StockStore) {\n  fun left() = 1\n}\n',
    };
    expect(finderFor(files)(STORE)).toBe('shop.stock.Stock');
  });

  it.each([
    [
      'a class that is not public',
      'class StockService {\n  StockStore s;\n  public void a() {}\n}\n',
    ],
    [
      'a class that uses another one',
      'public class StockService {\n  Cache s;\n  public void a() {}\n}\n',
    ],
    ['a class without a public method', 'public class StockService {\n  StockStore s;\n}\n'],
    [
      'a class that only mentions it',
      '/** Not StockStore. */\npublic class StockService {\n  public void a() {}\n}\n',
    ],
    [
      'a wiring class',
      '@Configuration\npublic class StockService {\n  public StockStore a() {}\n}\n',
    ],
  ])('leaves out %s', (_, source) => {
    expect(finderFor({ [`${MAIN}/stock/StockService.java`]: source })(STORE)).toBeUndefined();
  });

  it('leaves out a Kotlin class that is internal', () => {
    const files = {
      [`${MAIN}/stock/Stock.kt`]:
        'internal class Stock(private val store: StockStore) {\n  fun left() = 1\n}\n',
    };
    expect(finderFor(files)(STORE)).toBeUndefined();
  });

  it('finds nothing for a class without a source file or a package', () => {
    const root = projectWith(SERVICE);
    expect(publicUserFinder(root, () => undefined)(STORE)).toBeUndefined();
    expect(publicUserFinder(root, fileOf)('StockStore')).toBeUndefined();
    expect(publicUserFinder(root, fileOf)('gone.stock.internal.Store')).toBeUndefined();
  });
});

describe('the message of an ArchUnit finding', () => {
  it('states the rule with its reason and names the way in', () => {
    expect(messageFor('shop.orders.Orders', SERVICE)).toBe(
      `ArchUnit rule internals violated by shop.orders.Orders (1 violation): Method <shop.orders.Orders.run()> calls method <${STORE}.reserve(int)>. The rule: ${STATED}, because its public classes are the way in. shop.stock.StockService already uses StockStore: look there for a public method to call instead`,
    );
  });

  it('names no way in for a caller of the same feature, or when there is none', () => {
    expect(messageFor('shop.stock.Report', SERVICE)).not.toContain('already uses');
    expect(messageFor('shop.orders.Orders', {})).not.toContain('already uses');
    expect(messageFor('shop.orders.Orders')).not.toContain('already uses');
  });
});
