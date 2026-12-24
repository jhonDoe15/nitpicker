import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { joinsFact } from './joins-fact.mts';

const roots: string[] = [];
afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-joins-fact-')));
  roots.push(root);
  for (const [file, text] of Object.entries({ 'src/a.ts': '', ...files })) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return path.join(root, 'src', 'a.ts');
}

const MANIFEST = JSON.stringify({ dependencies: { '@mikro-orm/core': '^6.0.0' } });

describe('what the MikroORM config says about a find without a strategy', () => {
  it.each([
    ["export default { loadStrategy: 'joined' };", 'joined'],
    ['export default { "loadStrategy": LoadStrategy.JOINED, };', 'joined'],
    ["export default { loadStrategy: 'select-in' };", 'not-joined'],
    ['export default { loadStrategy: LoadStrategy.BALANCED };', 'not-joined'],
    ['export default { loadStrategy: process.env.STRATEGY };', 'not-joined'],
    ["export default { loadStrategy: fast ? 'joined' : 'select-in' };", 'not-joined'],
    ['export default { loadStrategy };', 'not-joined'],
    [
      "export default { entities: ['dist/*.js'], loadStrategy: 'select-in', src: ['a/**/*.ts'] };",
      'not-joined',
    ],
    ["export default { loadStrategy: 'joined' as const };", 'joined'],
    ['config.loadStrategy = LoadStrategy.JOINED;', 'joined'],
    ["export default { debug: true,//loadStrategy: 'joined',\n};", 'version-default'],
    ["export default { url: 'postgres://db' };", 'version-default'],
    ["export default {\n  // loadStrategy: 'joined',\n};", 'version-default'],
    ["/* loadStrategy: 'joined' */ export default {};", 'version-default'],
    ["export default { url: 'postgres://db', loadStrategy: 'joined' };", 'joined'],
  ])('reads %s as %s', (config, strategy) => {
    const filename = project({ 'package.json': MANIFEST, 'src/mikro-orm.config.ts': config });

    expect(joinsFact(filename)).toEqual({ 'load-strategy': strategy });
  });

  it('leaves the choice to the version without a config or a manifest', () => {
    expect(joinsFact(project({ 'package.json': MANIFEST }))).toEqual({
      'load-strategy': 'version-default',
    });
    expect(joinsFact(project({}))).toEqual({ 'load-strategy': 'version-default' });
  });

  it('does not pick one of two configs that disagree', () => {
    const filename = project({
      'package.json': MANIFEST,
      'mikro-orm.config.ts': "export default { loadStrategy: 'joined' };",
      'src/mikro-orm.config.ts': "export default { loadStrategy: 'select-in' };",
    });

    expect(joinsFact(filename)).toEqual({ 'load-strategy': 'not-joined' });
  });
});

function manifestWith(section: string, ...names: string[]): string {
  return JSON.stringify({ [section]: Object.fromEntries(names.map((name) => [name, '^6.0.0'])) });
}

describe('what the MikroORM driver says about a find', () => {
  const MONGO = manifestWith('dependencies', '@mikro-orm/core', '@mikro-orm/mongodb');
  const BOTH = manifestWith('dependencies', '@mikro-orm/mongodb', '@mikro-orm/postgresql');
  const SQL = manifestWith('dependencies', '@mikro-orm/core', '@mikro-orm/sqlite');
  const JOINED_CONFIG = { 'mikro-orm.config.ts': "export default { loadStrategy: 'joined' };" };

  it.each([
    ['never joins on MongoDB', { 'package.json': MONGO }, 'never-joined'],
    [
      'never joins on MongoDB, whatever the config asks',
      { 'package.json': MONGO, ...JOINED_CONFIG },
      'never-joined',
    ],
    [
      'reads the driver from the workspace root',
      { 'package.json': MONGO, 'src/package.json': MANIFEST },
      'never-joined',
    ],
    [
      'goes by the driver of the nearest package',
      { 'package.json': MONGO, 'src/package.json': SQL },
      'version-default',
    ],
    [
      'reads a driver among the development dependencies',
      { 'package.json': manifestWith('devDependencies', '@mikro-orm/mongodb') },
      'never-joined',
    ],
    [
      'reads the driver from the workspace root past an unreadable manifest',
      { 'package.json': MONGO, 'src/package.json': '{' },
      'never-joined',
    ],
    ['does not choose between two drivers', { 'package.json': BOTH }, 'not-joined'],
    ['takes the config with two drivers', { 'package.json': BOTH, ...JOINED_CONFIG }, 'joined'],
    ['leaves an SQL driver to the version', { 'package.json': SQL }, 'version-default'],
  ])('%s', (_name, files, strategy) => {
    expect(joinsFact(project(files))).toEqual({ 'load-strategy': strategy });
  });
});
