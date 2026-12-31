import { Linter } from 'eslint';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import tseslint from 'typescript-eslint';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { askedRule } from '../../test-support/engine-cases/asked/asked-rule.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const ruleTester = typescriptRuleTester();
const roots: string[] = [];

const plugins = { nitpicker: { rules: { 'file-name-casing': askedRule('file-name-casing') } } };

afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function folderWith(names: string[]) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-file-names-'));
  roots.push(root);
  mkdirSync(path.join(root, 'src'));
  for (const name of names) {
    writeFileSync(path.join(root, 'src', name), '');
  }
  return path.join(root, 'src');
}

const snakeFolder = folderWith(['a_b.ts', 'c_d.ts', 'e_f.ts', 'index.ts']);
const smallFolder = folderWith(['a_b.ts', 'c_d.ts']);
const tiedFolder = folderWith(['a_b.ts', 'c_d.ts', 'e-f.ts', 'g-h.ts']);
const otherTiedFolder = folderWith(['a_b.ts', 'c_d.ts', 'e-f.ts', 'g-h.ts']);
const code = 'export const a = 1;';

ruleTester.run('file-name-casing', {
  valid: [
    { code, filename: 'src/user-profile.ts' },
    { code, filename: 'src/index.ts', options: [{ casing: 'snake_case' }] },
    { code, filename: 'src/userProfile.ts', options: [{ casing: 'camelCase' }] },
    { code, filename: 'src/user_profile.ts', options: [{ casing: 'snake_case' }] },
    { code, filename: 'src/UserProfile.tsx' },
    { code, filename: 'src/UserProfile.ts', options: [{ casing: 'camelCase' }] },
    { code: 'export function useAuth() {}', filename: 'src/useAuth.ts' },
    {
      code: 'export const useSession = () => 1;',
      filename: 'src/hooks/useSession.tsx',
      options: [{ casing: 'snake_case' }],
    },
    { code, filename: 'src/404.tsx', options: [{ casing: 'camelCase' }] },
    { code, filename: 'app/not-found.tsx', options: [{ casing: 'snake_case' }] },
    { code, filename: 'src/fr-CA.ts', options: [{ casing: 'camelCase' }] },
    { code, filename: 'src/foo.min.js', options: [{ casing: 'snake_case' }] },
    { code, filename: 'src/chunk-3f9a1c2b.js', options: [{ casing: 'camelCase' }] },
    { code, filename: 'src/__generated__/UserQuery.graphql.ts' },
    { code, filename: 'tests/fixtures/some_file.ts' },
    { code, filename: 'vite.config.ts' },
    { code, filename: 'app/routes/[id].tsx' },
    { code, filename: 'app/routes/posts_.$id.tsx' },
    { code, filename: 'app/routes/sitemap[.]xml.ts' },
    { code, filename: 'app/routes/_layout.tsx' },
    { code, filename: 'app/routes/+page.server.ts' },
    { code: '', filename: 'src/_internal.ts' },
    { code, filename: path.join(snakeFolder, 'g_h.ts') },
    { code, filename: path.join(smallFolder, 'e-f.ts') },
    { code, filename: path.join(tiedFolder, 'i-j.ts') },
    {
      code,
      filename: path.join(snakeFolder, 'g-h.ts'),
      options: [{ casing: 'kebab-case', pinned: true }],
    },
  ],
  invalid: [
    {
      code,
      filename: 'src/useCase.ts',
      errors: [{ messageId: 'casing', data: { name: 'useCase.ts', casing: 'kebab-case' } }],
    },
    {
      code: 'export function useAuth() {}',
      filename: 'src/useCase.ts',
      errors: [{ messageId: 'casing' }],
    },
    {
      code,
      filename: 'src/userProfile.ts',
      errors: [
        { messageId: 'casing', data: { name: 'userProfile.ts', casing: 'kebab-case' }, line: 1 },
      ],
    },
    {
      code,
      filename: 'src/user-profile.test.ts',
      options: [{ casing: 'camelCase' }],
      errors: [
        { messageId: 'casing', data: { name: 'user-profile.test.ts', casing: 'camelCase' } },
      ],
    },
    {
      code,
      filename: 'src/user_profile.ts',
      errors: [{ messageId: 'casing' }],
    },
    {
      code,
      filename: path.join(snakeFolder, 'g-h.ts'),
      errors: [
        { messageId: 'folderCasing', data: { name: 'g-h.ts', casing: 'snake_case' }, line: 1 },
      ],
    },
    {
      code,
      filename: path.join(snakeFolder, 'g_h.ts'),
      options: [{ casing: 'kebab-case', pinned: true }],
      errors: [{ messageId: 'casing', data: { name: 'g_h.ts', casing: 'kebab-case' } }],
    },
    {
      code,
      filename: path.join(smallFolder, 'e-f.ts'),
      options: [{ casing: 'snake_case' }],
      errors: [{ messageId: 'casing', data: { name: 'e-f.ts', casing: 'snake_case' } }],
    },
    {
      code,
      filename: path.join(otherTiedFolder, 'iJ.ts'),
      errors: [{ messageId: 'casing', data: { name: 'iJ.ts', casing: 'kebab-case' } }],
    },
  ],
});

describe('file-name-casing messages', () => {
  function messageFor(filename: string) {
    const cwd = path.isAbsolute(filename) ? path.dirname(path.dirname(filename)) : process.cwd();
    const [first] = new Linter({ cwd }).verify(
      code,
      [
        {
          files: ['**/*.ts'],
          languageOptions: { parser: tseslint.parser },
          plugins,
          rules: { 'nitpicker/file-name-casing': ['error', { casing: 'kebab-case' }] },
        },
      ],
      { filename },
    );
    return first?.message;
  }

  it('names the casing and both ways out', () => {
    expect(messageFor('src/userProfile.ts')).toBe(
      'File name "userProfile.ts" is not kebab-case, which this project uses for file names. Rename it, pin a different casing with "conventions": { "typescript.fileNames": "camelCase" } in nitpicker.config.json. An exception fits only when the name is deliberate.',
    );
  });

  it('names the folder casing and the exception', () => {
    expect(messageFor(path.join(snakeFolder, 'g-h.ts'))).toBe(
      'File name "g-h.ts" is not snake_case, which most other files in this folder use. Rename it. An exception fits only when the name is deliberate.',
    );
  });
});

describe('file-name-casing and files marked as generated', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  function messagesFor(generatedFiles: string[], relative: string) {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-generated-names-'));
    roots.push(root);
    mkdirSync(path.join(root, 'src'));
    for (const file of generatedFiles) {
      writeFileSync(path.join(root, file), '');
    }
    writeFileSync(path.join(root, 'policy.json'), JSON.stringify({ generatedFiles }));
    vi.stubEnv(HEAD_POLICY_ENV, path.join(root, 'policy.json'));
    return new Linter({ cwd: root })
      .verify(
        code,
        [
          {
            files: ['**/*.ts'],
            languageOptions: { parser: tseslint.parser },
            plugins,
            rules: { 'nitpicker/file-name-casing': ['error', { casing: 'kebab-case' }] },
          },
        ],
        { filename: path.join(root, relative) },
      )
      .map(({ messageId }) => messageId);
  }

  it('does not flag a file the project marks as generated', () => {
    expect(messagesFor(['src/user_query.ts'], 'src/user_query.ts')).toEqual([]);
  });

  it('flags the same name when nothing marks it as generated', () => {
    expect(messagesFor([], 'src/user_query.ts')).toEqual(['casing']);
  });

  it('does not let marked generated siblings set the folder majority', () => {
    const generated = ['src/g_a.ts', 'src/g_b.ts', 'src/g_c.ts'];

    expect(messagesFor(generated, 'src/own_file.ts')).toEqual(['casing']);
  });
});
