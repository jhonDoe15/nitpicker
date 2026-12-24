import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { runProof } from '../proof.mts';
import { sha256 } from '../sources.mts';
import { repository } from './repository.mts';

type Shape = Readonly<Record<string, unknown>>;

const SCRIPT = `
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
const [base, dir, list, out] = process.argv.slice(2);
const findings = readFileSync(list, 'utf8').split('\\n').filter(Boolean)
  .filter((file) => readFileSync(path.join(dir, file), 'utf8').includes('DROP'))
  .flatMap((file) => [
    { file, rule: 'drop', line: 1, column: 1, message: 'drop' },
    ...(base === '' ? [] : [{ file: path.join(base, file), rule: 'drop', line: 1, column: 1, message: 'was' }]),
  ]);
writeFileSync(out, JSON.stringify({ findings }));
`;

const repo = repository();
const clean = repo.commit({
  'src/p/A.java': 'class A {\n  int a = 1;\n}\n',
  'db/1.sql': 'SELECT 1;\n',
});
const buggy = repo.commit({
  'src/p/A.java': 'class A {\n  int a = BUG;\n}\n',
  'db/1.sql': 'DROP x;\n',
});
writeFileSync(path.join(repo.root, 'probe.mts'), SCRIPT);

afterAll(() => {
  repo.remove();
});

function folderOf(name: string, proof: Shape, cases: readonly Shape[]): string {
  const folder = path.join(repo.root, name);
  mkdirSync(folder, { recursive: true });
  const pinned = cases.map((one, index) => ({
    name: `case-${String(index)}`,
    repo: repo.url,
    commit: buggy,
    files: ['src'],
    at: [{ file: 'src/p/A.java', lines: [2, 2] }],
    ...one,
  }));
  const value = { language: 'java', rules: ['bug'], ...proof, cases: pinned };
  writeFileSync(path.join(folder, 'proof.json'), JSON.stringify(value));
  return folder;
}

function evidence(folder: string): unknown {
  expect(runProof(repo.setup(), 'run', folder)).toBe(0);
  return parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
}

function caseOf(found: unknown): unknown {
  return listOf(fieldOf(found, 'cases'))[0];
}

function judge(folder: string, list: string, verdict: string): void {
  const file = path.join(folder, 'judgements.json');
  const found = listOf(fieldOf(caseOf(evidence(folder)), list));
  const earlier = found.map((one): [string, Shape] => [
    textOf(fieldOf(one, 'key')),
    { verdict, reason: 'seen' },
  ]);
  const previous = existsSync(file) ? parseJson(readFileSync(file, 'utf8')) : {};
  const merged = { ...fieldsOf(previous), ...Object.fromEntries(earlier) };
  writeFileSync(file, JSON.stringify(merged));
}

describe('rule proof runners', () => {
  it('does not count a debatable finding as a reported problem', () => {
    const folder = folderOf('debatable', {}, [{ kind: 'fix', fixed: clean }]);
    judge(folder, 'findings', 'debatable');
    expect(fieldOf(caseOf(evidence(folder)), 'caught')).toBe('no');
    expect(fieldOf(evidence(folder), 'status')).toBe('not-supported');
    expect(fieldOf(evidence(folder), 'missed')).toEqual(['case-0']);
  });

  it('is not silent when the fix only rewrites the reported line', () => {
    const renamed = repo.commit({ 'src/p/A.java': 'class A {\n  int b = BUG;\n}\n' });
    const folder = folderOf('renamed', {}, [{ kind: 'fix', fixed: renamed }]);
    judge(folder, 'findings', 'true');
    judge(folder, 'after', 'same');
    expect(fieldOf(caseOf(evidence(folder)), 'silentAfterFix')).toBe('no');
  });

  it('runs a seeded case on the patched code and lets the fix delete a file', () => {
    const folder = folderOf('seeded', {}, [{ kind: 'seeded', commit: clean, patch: 'seed.patch' }]);
    const patch = [
      '--- a/src/p/A.java',
      '+++ b/src/p/A.java',
      '@@ -1,3 +1,3 @@',
      ' class A {',
      '-  int a = 1;',
      '+  int a = BUG;',
      ' }',
      '',
    ];
    writeFileSync(path.join(folder, 'seed.patch'), patch.join('\n'));
    judge(folder, 'findings', 'true');
    expect(fieldOf(evidence(folder), 'status')).toBe('supported-seeded-only');

    const deleted = repo.commit({ 'db/1.sql': undefined });
    const gone = folderOf('gone', {}, [{ kind: 'fix', fixed: deleted, files: ['src', 'db'] }]);
    expect(fieldOf(caseOf(evidence(gone)), 'caught')).toBe('no');
  });

  it('blocks support when the engine could not check a file', () => {
    const unread = repo.commit({ 'src/p/A.java': 'class A {\n  int a = BUG; // UNREADABLE\n}\n' });
    const folder = folderOf('unread', {}, [{ kind: 'sample', commit: unread }]);
    expect(fieldOf(caseOf(evidence(folder)), 'unread')).toEqual(['src/p/A.java (no-types)']);
  });

  it('blocks support when another rule gives no answer for the file with the problem', () => {
    const broken = 'class A {\n  int a = BUG; // UNANSWERED\n}\n';
    const quiet = 'class A {\n  int a = BUG;\n}\n';
    const fixed = repo.commit({ 'src/p/A.java': 'class A {\n}\n' });
    const same = repo.commit({ 'src/p/A.java': broken });
    const other = repo.commit({ 'src/p/A.java': quiet, 'src/p/B.java': '// UNANSWERED\n' });
    function unreadAt(name: string, commit: string): unknown {
      const folder = folderOf(name, {}, [{ kind: 'fix', commit, fixed }]);
      return fieldOf(caseOf(evidence(folder)), 'unread');
    }
    expect(unreadAt('unanswered-here', same)).toEqual(['src/p/A.java (not-answered)']);
    expect(unreadAt('unanswered-elsewhere', other)).toEqual([]);
  });

  it.each(['rust', 'typescript'])('compares a %s rule with the other rules', (language) => {
    const file = language === 'rust' ? 'code/a.rs' : 'code/a.ts';
    const commit = repo.commit({ [file]: 'x\nBUG TODO\n' });
    const fix = repo.commit({ [file]: 'x\n' });
    const at = [{ file, lines: [2, 2] }];
    const folder = folderOf(language, { language }, [
      { kind: 'fix', commit, fixed: fix, files: ['code'], at },
    ]);
    const rules = listOf(fieldOf(caseOf(evidence(folder)), 'today')).map((one) =>
      fieldOf(one, 'rule'),
    );
    expect(rules).toEqual(['todo']);
  });

  it('compares without the rules that need types', () => {
    const commit = repo.commit({ 'code/a.ts': 'x\nBUG UNTYPED\n' });
    const fix = repo.commit({ 'code/a.ts': 'x\n' });
    const at = [{ file: 'code/a.ts', lines: [2, 2] }];
    const folder = folderOf('untyped', { language: 'typescript' }, [
      { kind: 'fix', commit, fixed: fix, files: ['code'], at },
    ]);
    expect(fieldOf(caseOf(evidence(folder)), 'unread')).toEqual([]);
  });

  it('runs a script against a base commit', () => {
    const proof = {
      runner: 'script',
      rules: ['drop'],
      command: ['probe.mts', '{base}', '{dir}', '{list}', '{out}'],
    };
    const folder = folderOf('script', proof, [
      { kind: 'sample', base: clean, files: ['db'], at: [] },
    ]);
    const files = listOf(fieldOf(caseOf(evidence(folder)), 'findings')).map((one) =>
      fieldOf(one, 'file'),
    );
    expect(files).toEqual(['base/db/1.sql', 'db/1.sql']);
    expect(runProof(repo.setup(), 'check', folder)).toBe(0);
  });

  it('keeps the findings of a probe rule under proof, and drops other probe rows', () => {
    const row = "file: 'db/1.sql', line: 1, column: 1, message: 'seen'";
    const rows = `[{ ${row}, rule: '_fact' }, { ${row}, rule: '_other' }]`;
    const script = `import { writeFileSync } from 'node:fs';
writeFileSync(process.argv[2], JSON.stringify({ findings: ${rows} }));
`;
    writeFileSync(path.join(repo.root, 'fact.mts'), script);
    const proof = { runner: 'script', rules: ['_fact'], command: ['fact.mts', '{out}'] };
    const folder = folderOf('fact', proof, [{ kind: 'sample', files: ['db'], at: [] }]);
    const found = listOf(fieldOf(caseOf(evidence(folder)), 'findings'));
    expect(found.map((one) => fieldOf(one, 'rule'))).toEqual(['_fact']);
  });

  it('compiles a case for the effects runner', () => {
    const commit = repo.commit({ 'src/p/A.java': 'package p;\nclass A {}\n' });
    const compiled = folderOf('effects', { runner: 'effects' }, [{ kind: 'sample', commit }]);
    const files = listOf(fieldOf(caseOf(evidence(compiled)), 'findings')).map((one) =>
      fieldOf(one, 'file'),
    );
    expect(files).toEqual(['src/p/A.java']);
  });

  it('gives each version of a case its own runtime class path', () => {
    const [plain, provider] = ['PLAIN', 'PROVIDER'].map((text) => {
      const jar = { url: 'https://example.invalid/a.jar', sha256: sha256(text) };
      const jars = path.join(repo.root, 'cache/jars');
      mkdirSync(jars, { recursive: true });
      writeFileSync(path.join(jars, `${jar.sha256}.jar`), text);
      return jar;
    });
    const fix = { kind: 'fix', fixed: buggy, runtimeClasspath: [plain] };
    const same = folderOf('same-jars', {}, [fix]);
    judge(same, 'findings', 'true');
    expect(fieldOf(caseOf(evidence(same)), 'silentAfterFix')).toBe('no');
    const added = folderOf('added-jar', {}, [{ ...fix, fixedRuntimeClasspath: [plain, provider] }]);
    judge(added, 'findings', 'true');
    expect(fieldOf(caseOf(evidence(added)), 'caught')).toBe('yes');
    expect(fieldOf(caseOf(evidence(added)), 'silentAfterFix')).toBe('yes');
  });

  it('names the findings that are gone', () => {
    const folder = folderOf('changed', {}, [{ kind: 'sample' }]);
    const commit = repo.commit({ 'src/p/A.java': 'class A {\n  int a = BUG;\n}\n' });
    folderOf('changed', {}, [{ kind: 'sample', commit }]);
    evidence(folder);
    folderOf('changed', {}, [{ kind: 'sample', commit: clean }]);
    const printed: string[] = [];
    expect(runProof(repo.setup(printed), 'check', folder)).toBe(1);
    expect(printed.at(-1)).toMatch(
      /^evidence\.json differs from this run\ncase-0: gone [0-9a-f]{12} src\/p\/A\.java\n$/u,
    );
  });
});
