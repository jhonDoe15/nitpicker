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

describe('whether a MikroORM find without a strategy joins', () => {
  it('joins on MikroORM 6 without a select-in default', () => {
    expect(joinsFact(project({ 'package.json': MANIFEST }))).toEqual({
      'joins-by-default': 'true',
    });
  });

  it('selects in when the MikroORM config makes select-in the default', () => {
    const filename = project({
      'package.json': MANIFEST,
      'mikro-orm.config.ts': "export default { loadStrategy: 'select-in' };",
    });
    expect(joinsFact(filename)).toEqual({ 'joins-by-default': 'false' });
  });

  it('selects in on MikroORM 5', () => {
    const filename = project({
      'package.json': MANIFEST,
      'node_modules/@mikro-orm/core/package.json': JSON.stringify({ version: '5.9.8' }),
    });
    expect(joinsFact(filename)).toEqual({ 'joins-by-default': 'false' });
  });
});
