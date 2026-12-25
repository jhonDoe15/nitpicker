import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import { normalizeDeadCode, withDeadCodeSourceHashes } from './dead-code.mts';

const tree = scratchTrees('dead-code-');

const manifestReport = {
  issues: [
    {
      file: 'package.json',
      dependencies: [{ name: 'left-pad', line: 14, col: 5 }],
      devDependencies: [{ name: 'ms', line: 20, col: 5 }],
      binaries: [{ name: 'docker' }],
    },
    {
      file: 'src/main/a.ts',
      unlisted: [{ name: 'commander', line: 2, col: 1 }],
      unresolved: [{ name: './missing.js', line: 3, col: 1 }],
    },
  ],
};

describe('dependency findings', () => {
  const findings = normalizeDeadCode(manifestReport, 'dead-code');

  it('enforces unused, unlisted and unresolved entries under their own rule ids', () => {
    expect(
      findings.map(({ rule, path, classification }) => `${rule} ${path} ${classification}`),
    ).toEqual([
      'unused-dependency package.json enforceable',
      'unused-dependency package.json enforceable',
      'binaries package.json descriptive',
      'unlisted-dependency src/main/a.ts enforceable',
      'unresolved-import src/main/a.ts enforceable',
    ]);
  });

  it('names the allowed form and the exception route in each message', () => {
    const [unused, , , unlisted, unresolved] = findings.map(({ message }) => message);

    expect(unused).toBe(
      'Unused dependency left-pad: nothing imports or runs it. Remove it from package.json. ' +
        'If this is intended, add {"rule":"unused-dependency","paths":["package.json"],' +
        '"packages":["left-pad"],"reason":"..."} ' +
        'to "exceptions" in nitpicker.config.json.',
    );
    expect(unlisted).toBe(
      'Package commander is imported but not listed in package.json. ' +
        'Add it to dependencies (devDependencies for tests and tooling). ' +
        'If this is intended, add {"rule":"unlisted-dependency","paths":["src/main/a.ts"],' +
        '"packages":["commander"],"reason":"..."} ' +
        'to "exceptions" in nitpicker.config.json.',
    );
    expect(unresolved).toBe(
      'Import ./missing.js resolves to no file or package. ' +
        'Fix the path, or install the package and list it in package.json. ' +
        'If this is intended, add {"rule":"unresolved-import","paths":["src/main/a.ts"],' +
        '"packages":["./missing.js"],"reason":"..."} ' +
        'to "exceptions" in nitpicker.config.json.',
    );
  });

  it('keys an entry by package name so a version bump is not a new finding', () => {
    const [unused] = findings;

    expect(unused?.identity).toBe('name:left-pad|occurrence:1');
    expect(unused?.location).toEqual({ line: 14, column: 5 });
  });

  it('counts a name listed twice as two entries', () => {
    const report = {
      issues: [
        {
          file: 'package.json',
          dependencies: [{ name: 'ms' }],
          devDependencies: [{ name: 'ms' }],
        },
      ],
    };

    expect(normalizeDeadCode(report, 'dead-code').map(({ identity }) => identity)).toEqual([
      'name:ms|occurrence:1',
      'name:ms|occurrence:2',
    ]);
  });

  it('drops the findings an exceptions entry lifts for their path', () => {
    const exceptions = [
      { rule: 'unused-dependency', paths: ['package.json'], reason: 'loaded by a plugin' },
      { rule: 'unlisted-dependency', paths: ['scripts/**'], reason: 'wrong path' },
    ];

    expect(
      normalizeDeadCode(manifestReport, 'dead-code', { exceptions }).map(({ rule }) => rule),
    ).toEqual(['binaries', 'unlisted-dependency', 'unresolved-import']);
  });

  it('lifts only the listed packages when the exception names them', () => {
    const exceptions = [
      {
        rule: 'unused-dependency',
        paths: ['package.json'],
        packages: ['ms', 'other'],
        reason: 'loaded by a plugin',
      },
      {
        rule: 'unresolved-import',
        paths: ['src/**'],
        packages: ['./missing.js'],
        reason: 'generated',
      },
    ];

    expect(
      normalizeDeadCode(manifestReport, 'dead-code', { exceptions }).map(
        ({ rule, identity }) => `${rule} ${identity}`,
      ),
    ).toEqual([
      'unused-dependency name:left-pad|occurrence:1',
      'binaries name:docker|occurrence:1',
      'unlisted-dependency name:commander|occurrence:1',
    ]);
  });
});

describe('unused files', () => {
  it('explain what to do whether knip lists them as files or as an issue category', () => {
    const report = {
      files: ['src/a.ts'],
      issues: [{ file: 'src/b.ts', files: [{ name: 'src/b.ts' }] }],
    };

    expect(normalizeDeadCode(report, 'dead-code').map(({ message }) => message)).toEqual([
      'Unused file: src/a.ts. Nothing imports it. Delete it, or import it where it is needed. A file loaded by its path at run time needs an entry in `layout.entryPoints`.',
      'Unused file: src/b.ts. Nothing imports it. Delete it, or import it where it is needed. A file loaded by its path at run time needs an entry in `layout.entryPoints`.',
    ]);
  });
});

describe('entries a knip report leaves partly empty', () => {
  it('names an unused file given as an object and drops one with no path', () => {
    const findings = normalizeDeadCode(
      { files: [{ path: 'src/a.ts' }, { path: '' }, {}] },
      'dead-code',
    );

    expect(findings.map(({ path }) => path)).toEqual(['src/a.ts']);
  });

  it('takes a plain string as the entry name and column 1 where there is none', () => {
    const [plain, located] = normalizeDeadCode(
      { issues: [{ file: 'package.json', binaries: ['docker', { name: 'jq', line: 4 }] }] },
      'dead-code',
    );

    expect([plain?.message, plain?.location, located?.location]).toEqual([
      'binaries: docker',
      undefined,
      { line: 4, column: 1 },
    ]);
  });

  it('hashes a report without files or issues, and an entry without a name', () => {
    const root = tree({ 'src/a.ts': 'export const a = 1;\n' });

    expect(withDeadCodeSourceHashes({}, root)).toEqual({ files: [], issues: [] });
    expect(
      withDeadCodeSourceHashes({ issues: [{ file: 'src/a.ts', exports: [{ line: 1 }] }] }, root),
    ).toEqual({
      files: [],
      issues: [
        {
          file: 'src/a.ts',
          exports: [{ line: 1, sourceHash: hash('export const a = 1;'), usedInFile: false }],
        },
      ],
    });
  });
});
