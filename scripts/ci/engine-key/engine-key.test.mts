import { globSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldAt } from '../../json/fields.mts';
import { matchesPaths } from '../affected-jobs.mts';

const root = path.resolve(import.meta.dirname, '../../..');
const action: unknown = parse(
  readFileSync(path.join(root, '.github/actions/engine/action.yml'), 'utf8'),
);

function hashedPatterns(key: string): string[] {
  const expression = String(fieldAt(action, 'runs', 'steps', 0, 'env', key));
  return [...expression.matchAll(/'([^']+)'/g)].map(([, pattern = '']) => pattern);
}

function embeddedFiles(): string[] {
  return globSync('engine/src/**/*.rs', { cwd: root }).flatMap((source) => {
    const text = readFileSync(path.join(root, source), 'utf8');
    return [...text.matchAll(/\binclude(?:_str|_bytes)?!\(\s*"([^"]+)"/g)].map(([, name = '']) =>
      path.posix.join(path.posix.dirname(source.replaceAll(path.sep, '/')), name),
    );
  });
}

describe('the key the engine binary is stored under', () => {
  it('covers every file the engine embeds', () => {
    const embedded = embeddedFiles();
    const patterns = hashedPatterns('SOURCES');

    expect(embedded.includes('languages/java/gradle/errorprone/checks.json')).toBe(true);
    expect(embedded.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it('covers the sources, the crates, the toolchain and the build steps themselves', () => {
    const patterns = hashedPatterns('SOURCES');
    const built = [
      'engine/src/main.rs',
      'engine/Cargo.toml',
      'engine/Cargo.lock',
      'engine/rust-toolchain.toml',
      '.github/actions/engine/action.yml',
    ];

    expect(built.filter((file) => !matchesPaths(file, patterns))).toEqual([]);
  });

  it('embeds files only by a literal path, so the check above sees them all', () => {
    const unread = globSync('engine/src/**/*.rs', { cwd: root }).filter((source) =>
      /\binclude(?:_str|_bytes|_dir)?!\(\s*[^"\s]/.test(
        readFileSync(path.join(root, source), 'utf8'),
      ),
    );

    expect(unread).toEqual([]);
  });
});
