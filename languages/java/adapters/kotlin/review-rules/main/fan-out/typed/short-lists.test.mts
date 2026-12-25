import { describe, expect, it } from 'vitest';
import type { SourceFile } from '../../../spring/typed/spring-shapes.mts';
import { springViews } from '../../../spring/view/spring-view.mts';
import { projectIndex } from '../reach.mts';
import type { Collection, Frame } from './fan-out-types.mts';
import { statedShort } from './short-lists.mts';

function source(file: string, parts: Partial<SourceFile>): SourceFile {
  return {
    file,
    test: false,
    package: 'shop',
    imports: [],
    classes: [],
    functions: [],
    properties: [],
    scopes: [],
    invocations: [],
    exceptionUses: [],
    literals: [],
    nullReturns: [],
    catches: [],
    ...parts,
  };
}

const builder = { var: false, delegated: false, initializer: 'listOf' };

function global(name: string): NonNullable<SourceFile['globals']>[number] {
  return { name, line: 1, owner: '', ...builder };
}

function member(name: string, owner: string): SourceFile['properties'][number] {
  return { name, line: 1, owner, ...builder };
}

const LISTS = source('Lists.kt', {
  package: 'lists',
  globals: [global('MIRRORS'), global('BARE'), global('SPREAD')],
  topLevelProperties: [
    { name: 'MIRRORS', ...builder },
    { name: 'SPREAD', ...builder, spread: true },
  ],
  properties: [
    member('ALL', 'Hosts'),
    member('OWN', 'Config.Companion'),
    { name: 'LOADED', line: 1, owner: 'Hosts', var: false, delegated: false },
  ],
});

const BARE_FILE = source('Bare.kt', { package: 'bare', globals: [global('BARE')] });

function reader(imports: SourceFile['imports']): SourceFile {
  return source('Reader.kt', { imports });
}

function short(site: Partial<Frame>, imports: SourceFile['imports'] = []): boolean {
  const own = reader(imports);
  const views = springViews({
    files: [own, LISTS, BARE_FILE],
    projectFiles: [own, LISTS, BARE_FILE],
    projectRoot: '',
    javaRoots: [],
  });
  const [view] = views;
  return (
    view !== undefined &&
    statedShort(projectIndex(views), view, { id: 1, k: 'lambda', line: 1, ...site })
  );
}

function over(root: string, ...names: string[]): Collection {
  return { root, links: names.map((name) => ({ name })) };
}

const ALL_OF = (path: string): SourceFile['imports'] => [{ path, all: true }];
const ONE = (path: string): SourceFile['imports'] => [{ path, all: false }];

describe('statedShort on a checked size', () => {
  const checked = ['urls'];

  it('knows the name a loop or repeat counts', () => {
    expect(short({ checked, collection: over('urls', 'filter') })).toBe(true);
    expect(short({ checked, collection: over('this', 'urls', 'map') })).toBe(true);
    expect(short({ checked, host: 'repeat', argument: 'urls.size' })).toBe(true);
    expect(
      short({ checked, collection: { links: [], range: { from: '0', to: 'urls.lastIndex' } } }),
    ).toBe(true);
  });

  it('does not take a longer count for the checked one', () => {
    expect(short({ checked, host: 'repeat' })).toBe(false);
    expect(short({ checked, collection: over('urls', 'flatMap') })).toBe(false);
    expect(short({ checked, collection: over('this', 'urls', 'flatMap') })).toBe(false);
    expect(short({ checked, collection: over('this') })).toBe(false);
    expect(
      short({ checked, collection: { links: [], range: { from: '-n', to: 'urls.size' } } }),
    ).toBe(false);
    expect(short({ collection: over('urls') })).toBe(false);
    expect(short({ checked })).toBe(false);
  });
});

describe('statedShort on a list declared once', () => {
  it('follows an imported top-level list', () => {
    expect(short({ collection: over('MIRRORS') }, ONE('lists.MIRRORS'))).toBe(true);
    expect(short({ collection: over('MIRRORS', 'map') }, ALL_OF('lists'))).toBe(true);
    expect(short({ collection: over('MIRRORS') })).toBe(false);
    expect(short({ collection: over('SPREAD') }, ALL_OF('lists'))).toBe(false);
    expect(short({ collection: over('BARE') }, ALL_OF('bare'))).toBe(false);
  });

  it('follows a list of an object or a companion', () => {
    expect(short({ collection: over('Hosts', 'ALL') }, ONE('lists.Hosts'))).toBe(true);
    expect(short({ collection: over('Hosts', 'ALL', 'map') }, ONE('lists.Hosts.ALL'))).toBe(true);
    expect(short({ collection: over('Config', 'OWN') }, ALL_OF('lists'))).toBe(true);
    expect(short({ collection: over('Hosts', 'ALL') }, ALL_OF('lists.Hosts'))).toBe(true);
    expect(short({ collection: over('Hosts', 'ALL') })).toBe(false);
    expect(short({ collection: over('Hosts', 'ALL', 'flatMap') }, ALL_OF('lists'))).toBe(false);
    expect(short({ collection: over('Hosts', 'all') }, ALL_OF('lists'))).toBe(false);
    expect(short({ collection: over('Hosts', 'LOADED') }, ALL_OF('lists'))).toBe(false);
    expect(short({ collection: over('Hosts') }, ALL_OF('lists'))).toBe(false);
  });
});
