import path from 'node:path';
import { writeFileSync } from 'node:fs';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { runQualityDiff } from '../../../comparison/run-diff.mts';
import {
  parseArguments,
  POLICY_ROOT_OPTION,
  PROJECT_ROOT_OPTION,
} from '../../../../../languages/typescript/adapters/static-checks/arguments.mts';
import { runPrettier } from '../../../../../languages/typescript/adapters/static-checks/prettier.mts';
import {
  toolRoot,
  useStaticCheckFixtures,
  analyzer,
  policyFiles,
  filler,
} from './test-support/static-check-fixtures.mts';
import { type FileMap, writeFiles } from '../../../git/test-support/fixture-files.mts';
import { commit } from '../../../git/test-support/git-repository.mts';

const { createRepository, generatedSnapshot } = useStaticCheckFixtures();

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('static differential adapters: Prettier', () => {
  describe('prettier findings by touched lines', () => {
    const legacy = ['export const a={value:1}', ...filler(20), 'export const z = 1;', ''].join(
      '\n',
    );
    async function prettierDiff(initialFiles: FileMap, changedFiles: FileMap) {
      const repository = createRepository({
        ...policyFiles(),
        'tests/placeholder.ts': 'export const placeholder = true;\n',
        ...initialFiles,
      });
      writeFiles(repository.root, changedFiles);
      commit(repository.root, 'change');
      return runQualityDiff({
        repositoryRoot: repository.root,
        projectRelativePath: '.',
        headProjectRoot: toolRoot,
        requestedBaseRef: repository.baseRef,
        outputRoot: path.join(repository.root, 'reports/quality/diff'),
        analyzers: [
          analyzer({
            name: 'prettier-format',
            kind: 'prettier',
            configRelativePath: '.prettierrc.json',
            ignoreRelativePath: '.prettierignore',
            patterns: ['src/main/**/*.ts', 'tests/**/*.ts'],
          }),
        ],
      });
    }
    beforeAll(async () => {
      await prettierDiff({}, { 'src/main/warm.ts': 'export const warm = 1;\n' });
    });
    it('keeps a legacy unformatted region baselined when the edit is far away', async () => {
      const report = await prettierDiff(
        { 'src/main/legacy.ts': legacy },
        { 'src/main/legacy.ts': legacy.replace('export const z = 1;', 'export const z = 2;') },
      );

      expect(report.toolErrors).toEqual([]);
      expect(report.newFindings).toEqual([]);
      expect(report.unchangedFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/legacy.ts',
          identity: 'format-diff:21be5318beb85c3a6ff3440b',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 1, endLine: 1 },
        },
      ]);
    });
    it('fails when the edit lands inside the unformatted region', async () => {
      const report = await prettierDiff(
        { 'src/main/legacy.ts': legacy },
        { 'src/main/legacy.ts': legacy.replace('value:1', 'value:2') },
      );

      expect(report.newFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/legacy.ts',
          identity: 'format-diff:8a051786838f18724e9c186e',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 1, endLine: 1 },
        },
      ]);
    });
    it('keeps the finding identity stable when lines shift above the region', async () => {
      const base = ['export const top = 1;', legacy].join('\n');
      const report = await prettierDiff(
        { 'src/main/legacy.ts': base },
        {
          'src/main/legacy.ts': ['export const top = 1;', 'export const more = 1;', legacy].join(
            '\n',
          ),
        },
      );

      expect(report.newFindings).toEqual([]);
      expect(report.resolvedFindings).toEqual([]);
      expect(report.unchangedFindings).toHaveLength(1);
    });
    it('fails a new unformatted file', async () => {
      const report = await prettierDiff({}, { 'src/main/fresh.ts': 'export const fresh={a:1}\n' });

      expect(report.newFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/fresh.ts',
          identity: 'format-diff:fb042a0e28721a451f393e30',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 1, endLine: 1 },
        },
      ]);
    });
    it('fails a newly unformatted line in a formatted file', async () => {
      const formatted = 'export const a = 1;\n';
      const report = await prettierDiff(
        { 'src/main/ok.ts': formatted },
        { 'src/main/ok.ts': `${formatted}export const b={v:1}\n` },
      );

      expect(report.newFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/ok.ts',
          identity: 'format-diff:f56d25669f365e5afd0ac8af',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 2, endLine: 2 },
        },
      ]);
    });
    it('keeps a formatted file clean', async () => {
      const report = await prettierDiff(
        { 'src/main/ok.ts': 'export const a = 1;\n' },
        { 'src/main/ok.ts': 'export const a = 2;\n' },
      );

      expect(report.newFindings).toEqual([]);
      expect(report.unchangedFindings).toEqual([]);
    });
  });
  describe('prettier precedence between the project and nitpicker configs', () => {
    async function precedenceDiff(precedence: readonly string[] | undefined) {
      const repository = createRepository({
        ...policyFiles(),
        '.prettierrc': '{ "semi": false, "singleQuote": false }\n',
        'tests/placeholder.ts': 'export const placeholder = true;\n',
      });
      writeFiles(repository.root, { 'src/main/fresh.ts': 'export const fresh = "a"\n' });
      commit(repository.root, 'change');
      return runQualityDiff({
        repositoryRoot: repository.root,
        projectRelativePath: '.',
        headProjectRoot: repository.root,
        requestedBaseRef: repository.baseRef,
        outputRoot: path.join(repository.root, 'reports/quality/diff'),
        headPolicy: precedence === undefined ? {} : { tools: { prettier: { precedence } } },
        analyzers: [
          analyzer({
            name: 'prettier-format',
            kind: 'prettier',
            configRelativePath: '.prettierrc.json',
            ignoreRelativePath: '.prettierignore',
            patterns: ['src/main/**/*.ts', 'tests/**/*.ts'],
          }),
        ],
      });
    }
    it('formats with the nitpicker config by default', async () => {
      const report = await precedenceDiff(undefined);

      expect(report.toolErrors).toEqual([]);
      expect(report.newFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/fresh.ts',
          identity: 'format-diff:046e36fb31cb6cd60107aae3',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 1, endLine: 1 },
        },
      ]);
    });
    it('formats with the project config when it alone is listed', async () => {
      const report = await precedenceDiff(['project']);

      expect(report.toolErrors).toEqual([]);
      expect(report.newFindings).toEqual([]);
    });
    it('merges both configs and lets the first listed win', async () => {
      expect((await precedenceDiff(['project', 'nitpicker'])).newFindings).toEqual([]);
      expect((await precedenceDiff(['nitpicker', 'project'])).newFindings).toEqual([
        {
          tool: 'prettier-format',
          rule: 'prettier/prettier',
          path: 'src/main/fresh.ts',
          identity: 'format-diff:b2a1d02d8759b56690983826',
          message:
            'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.',
          classification: 'enforceable',
          location: { line: 1, endLine: 1 },
        },
      ]);
    });
  });
  function runPrettierOn(projectRoot: string, liveProjectRoot: string = toolRoot) {
    return runPrettier({
      ...parseArguments([
        '--analyzer-name',
        'prettier-format',
        '--kind',
        'prettier',
        PROJECT_ROOT_OPTION,
        projectRoot,
        '--live-project-root',
        liveProjectRoot,
        POLICY_ROOT_OPTION,
        toolRoot,
        '--config',
        'languages/typescript/preset/defaults/.prettierrc.json',
        '--ignore-path',
        'languages/typescript/preset/defaults/.prettierignore',
        '--pattern',
        '*.{ts,mts,mjs,json}',
        '--pattern',
        'src/main/**/*.ts',
        '--pattern',
        'src/legacy/**/*.ts',
        '--tool-root',
        toolRoot,
      ]),
      environment: process.env,
    });
  }
  it.each([{ precedence: ['nitpicker'] }, { precedence: ['project', 'nitpicker'] }])(
    'checks dotfiles and dot-folders with precedence %j, even without visible matches',
    async ({ precedence }) => {
      const projectRoot = generatedSnapshot();
      const policyFile = path.join(projectRoot, '..', 'policy.json');
      writeFileSync(policyFile, JSON.stringify({ tools: { prettier: { precedence } } }));
      vi.stubEnv(HEAD_POLICY_ENV, policyFile);
      writeFiles(projectRoot, {
        '.x.json': '{"value":1}\n',
        'src/main/.d/a.ts': 'export const a={value:1}\n',
        'src/main/node_modules/.bad.json': '{broken',
      });

      const findings = await runPrettierOn(projectRoot, projectRoot);

      expect(
        findings
          .map(({ path: file, rule }) => ({ file, rule }))
          .toSorted((a, b) => a.file.localeCompare(b.file)),
      ).toEqual([
        { file: '.x.json', rule: 'prettier/prettier' },
        { file: 'src/main/.d/a.ts', rule: 'prettier/prettier' },
      ]);
    },
  );
  it.each([{ precedence: ['nitpicker'] }, { precedence: ['project', 'nitpicker'] }])(
    'reports a file Prettier cannot parse and still checks the others, with precedence %j',
    async ({ precedence }) => {
      const projectRoot = generatedSnapshot();
      const policyFile = path.join(projectRoot, '..', 'policy.json');
      writeFileSync(policyFile, JSON.stringify({ tools: { prettier: { precedence } } }));
      vi.stubEnv(HEAD_POLICY_ENV, policyFile);
      writeFiles(projectRoot, {
        'archive.json': '{\n  "a": 1\n}\n\n{\n  "b": 2\n}\n',
        'src/main/loose.ts': 'export const a={value:1}\n',
      });

      const findings = await runPrettierOn(projectRoot, projectRoot);

      const byPath = findings.toSorted((a, b) => a.path.localeCompare(b.path));

      expect(
        byPath.map(({ path: file, rule, classification }) => ({ file, rule, classification })),
      ).toEqual([
        { file: 'archive.json', rule: 'prettier/file-not-parsed', classification: 'descriptive' },
        { file: 'src/main/loose.ts', rule: 'prettier/prettier', classification: 'enforceable' },
      ]);
      expect(byPath[0]?.message).toBe(
        'Prettier could not parse this file (The input should contain exactly one expression, but the ' +
          'first expression is followed by the unexpected character `{`. (5:1)), so its formatting was not ' +
          'checked; the other files were. If the file is not meant to parse, list it in .prettierignore.',
      );
    },
  );
  it('honors policy, project and layout ignores for hidden formatting candidates', async () => {
    const projectRoot = generatedSnapshot();
    const policyFile = path.join(projectRoot, '..', 'policy.json');
    writeFileSync(
      policyFile,
      JSON.stringify({
        tools: { prettier: { precedence: ['project', 'nitpicker'] } },
        exclude: ['src/main/.excluded/**'],
      }),
    );
    vi.stubEnv(HEAD_POLICY_ENV, policyFile);
    writeFiles(projectRoot, {
      '.prettierignore': 'src/main/.ignored/\n',
      '.nitpicker-hidden.json': '{broken',
      'src/main/.ignored/a.ts': 'export const = ;\n',
      'src/main/.excluded/a.ts': 'export const = ;\n',
      'src/main/.d/a.ts': 'export const a={value:1}\n',
    });

    const findings = await runPrettierOn(projectRoot, projectRoot);

    expect(findings.map(({ path: file }) => file)).toEqual(['src/main/.d/a.ts']);
  });
  it('ignores generated quality-diff files during formatting checks', async () => {
    const projectRoot = generatedSnapshot();
    writeFiles(projectRoot, {
      '.nitpicker-diff-dependency-cruiser.config.mjs': 'export default{temporary:true}\n',
      'src/main/formatted.ts': 'export const formatted = true;\n',
    });

    const findings = await runPrettierOn(projectRoot);

    expect(findings).toEqual([]);
  });
  it('reports a source file Prettier cannot parse as one finding next to the other files', async () => {
    const projectRoot = generatedSnapshot();
    writeFiles(projectRoot, {
      'src/main/broken.ts': 'export const = ;\n',
      'src/main/fresh.ts': 'export const fresh = "a"\n',
    });

    const findings = await runPrettierOn(projectRoot);

    expect(findings.map(({ path: file, rule }) => ({ file, rule }))).toEqual([
      { file: 'src/main/fresh.ts', rule: 'prettier/prettier' },
      { file: 'src/main/broken.ts', rule: 'prettier/file-not-parsed' },
    ]);
  });
  it.each([
    [['src/legacy/**'], { '.nitpicker-diff-prettier-exclude': '/src/main/**\n' }],
    [['src/legacy/**', '**/*.gen.ts'], {}],
  ])(
    'keeps exclusions %j on the classic CLI when the parallel CLI cannot take them',
    async (exclude, extraFiles) => {
      const projectRoot = generatedSnapshot();
      const policyFile = path.join(projectRoot, '..', 'policy.json');
      writeFileSync(policyFile, JSON.stringify({ exclude }));
      vi.stubEnv(HEAD_POLICY_ENV, policyFile);
      writeFiles(projectRoot, {
        ...extraFiles,
        'src/main/fresh.ts': 'export const fresh = "a"\n',
        'src/main/types.gen.ts': 'export const generated = "a"\n',
        'src/legacy/old.ts': 'export const old = "a"\n',
      });

      const findings = await runPrettierOn(projectRoot);

      expect(findings.map(({ path: file }) => file)).toEqual(
        exclude.includes('**/*.gen.ts')
          ? ['src/main/fresh.ts']
          : ['src/main/fresh.ts', 'src/main/types.gen.ts'],
      );
    },
  );
});
