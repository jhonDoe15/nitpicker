import { mkdirSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { proofOf } from '../../manifest.mts';
import { checkout, sha256, type Store, type Wanted } from '../../sources.mts';
import { executable, repository } from '../repository.mts';

const CURL = `#!/usr/bin/env node
const args = process.argv.slice(2);
require('node:fs').writeFileSync(args[args.indexOf('-o') + 1], 'jar of ' + args.at(-1));
`;
const URL = 'https://example.invalid/a.jar';

const repo = repository();
const commit = repo.commit({ 'src/A.java': 'class A {}\n' });
const tools = path.join(repo.root, 'tools');
mkdirSync(tools);
executable(tools, 'curl', CURL);

afterAll(() => {
  repo.remove();
});

function store(name: string): Store {
  const { environment } = repo.setup().store;
  const paths = `${tools}${path.delimiter}${environment['PATH'] ?? ''}`;
  return { cache: path.join(repo.root, name), environment: { ...environment, PATH: paths } };
}

function wanted(digest: string): readonly Wanted[] {
  const one = {
    name: 'one',
    kind: 'sample',
    repo: repo.url,
    commit,
    files: ['src'],
    classpath: [{ url: URL, sha256: digest }],
  };
  const value = { language: 'java', rules: ['bug'], cases: [one] };
  const proof = proofOf(JSON.stringify(value), path.join(repo.root, 'proof'));
  return proof.cases.map((found) => ({ proof, one: found, version: 'commit' }));
}

describe('a pinned jar', () => {
  it('is downloaded once it matches its pinned digest', () => {
    const cache = store('matching');
    const digest = sha256(`jar of ${URL}`);
    const jar = path.join(cache.cache, 'jars', `${digest}.jar`);

    expect(wanted(digest).map((one) => checkout(cache, one).jars)).toEqual([[jar]]);
    expect(readFileSync(jar, 'utf8')).toBe(`jar of ${URL}`);
  });

  it('is refused and removed when it does not match', () => {
    const cache = store('different');
    const pinned = 'b'.repeat(64);

    expect(() => wanted(pinned).map((one) => checkout(cache, one))).toThrow(
      `${URL} has sha256 ${sha256(`jar of ${URL}`)}, not the pinned ${pinned}`,
    );
    expect(readdirSync(path.join(cache.cache, 'jars'))).toEqual([]);
  });
});
