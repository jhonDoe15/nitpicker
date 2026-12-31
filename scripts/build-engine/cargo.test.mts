import { execFileSync } from 'node:child_process';
import { rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { built, useEngineWorktrees } from './test-support/engine-worktrees.mts';
import { prepareEngine } from './build-engine.mts';

const engineWorktrees = useEngineWorktrees('cargo-worktree-');
const SOURCE = 'engine/src/main.rs';
const TABLE = 'shared/library-behaviours/value.json';
const main = (value: string) =>
  `fn main() { print!("${value}|{}", include_str!("../../${TABLE}")); }`;

describe('Cargo freshness across engine worktrees', () => {
  it.each(['source', 'embedded table'])('rebuilds changed %s even with older mtimes', (changed) => {
    const { root, other } = engineWorktrees({
      '.github/actions/engine/action.yml':
        'runs:\n  steps:\n    - env:\n        SOURCES: ' +
        "hashFiles('engine/src/**', 'shared/library-behaviours/**', 'engine/Cargo.toml')\n",
      'engine/Cargo.toml':
        '[package]\nname = "nitpicker-engine"\nversion = "0.0.1"\nedition = "2024"\n',
      'engine/Cargo.lock':
        'version = 4\n[[package]]\nname = "nitpicker-engine"\nversion = "0.0.1"\n',
      [SOURCE]: main('A'),
      [TABLE]: '"A"',
    });
    writeFileSync(
      path.join(other, changed === 'source' ? SOURCE : TABLE),
      changed === 'source' ? main('B') : '"B"',
    );
    const old = new Date('2000-01-01');
    for (const folder of [root, other]) {
      for (const file of [SOURCE, TABLE]) {
        utimesSync(path.join(folder, file), old, old);
      }
    }
    const run = (binary: string) => execFileSync(binary, { encoding: 'utf8', timeout: 10_000 });
    const environment = process.env;
    const build = (folder: string) => built(prepareEngine(folder, { mode: 'build', environment }));
    expect(run(build(root))).toBe('A|"A"');
    const second = build(other);
    expect(run(second)).toBe(changed === 'source' ? 'B|"A"' : 'A|"B"');
    rmSync(second);
    expect(run(built(prepareEngine(other, { mode: 'restore', environment })))).toBe(
      changed === 'source' ? 'B|"A"' : 'A|"B"',
    );
  });
});
