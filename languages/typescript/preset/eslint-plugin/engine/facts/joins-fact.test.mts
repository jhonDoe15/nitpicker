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
