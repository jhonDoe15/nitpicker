import { execFileSync } from 'node:child_process';
import { rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { prepareEngine } from './build-engine.mts';

const project = useTempProjects('cargo-worktree-');
const SOURCE = 'engine/src/main.rs';
const TABLE = 'shared/library-behaviours/value.json';
const main = (value: string) =>
  `fn main() { print!("${value}|{}", include_str!("../../${TABLE}")); }`;

describe('Cargo freshness across engine worktrees', () => {
  it.each(['source', 'embedded table'])('rebuilds changed %s even with older mtimes', (changed) => {
    const root = project({
      '.github/actions/engine/key/action.yml':
        'runs:\n  steps:\n    - env:\n        SOURCES: ' +
        "hashFiles('engine/src/**', 'shared/library-behaviours/**', 'engine/Cargo.toml')\n",
      'engine/Cargo.toml':
        '[package]\nname = "nitpicker-engine"\nversion = "0.0.1"\nedition = "2024"\n',
      'engine/Cargo.lock':
        'version = 4\n[[package]]\nname = "nitpicker-engine"\nversion = "0.0.1"\n',
      [SOURCE]: main('A'),
      [TABLE]: '"A"',
    });
    const git = (...args: string[]) => execFileSync('git', args, { cwd: root });
    git('init', '-q');
    git('add', '.');
    git(
      '-c',
      'user.name=contributor',
      '-c',
      'user.email=contributor@users.noreply.github.com',
      'commit',
      '-qm',
      'fixture',
    );
    const other = path.join(root, 'other');
    git('worktree', 'add', '--quiet', '--detach', other);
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
    const run = (binary: string | undefined) => execFileSync(binary!, { encoding: 'utf8' });
    expect(run(prepareEngine(root))).toBe('A|"A"');
    const second = prepareEngine(other);
    expect(run(second)).toBe(changed === 'source' ? 'B|"A"' : 'A|"B"');
    rmSync(second!);
    expect(run(prepareEngine(other, { build: false }))).toBe(
      changed === 'source' ? 'B|"A"' : 'A|"B"',
    );
  });
});
