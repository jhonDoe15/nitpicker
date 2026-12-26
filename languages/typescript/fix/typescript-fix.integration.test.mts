import {
  chmodSync,
  existsSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import { fixWorkingTree, type FixOptions } from '../../../core/fix/run-fix.mts';
import type { FixInvocation } from '../../../core/fix/typed/fix-types.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import {
  fixOptions,
  fixtureGit,
  operationOf,
  resolveHeadPolicy,
  useGitFixtures,
  writeFiles,
} from './test-support/fix-test-support.mts';
import { DEFAULT_PRESET, loadLanguages } from '../../../core/languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);

const { createGitRepository } = useGitFixtures();

type Files = Readonly<Record<string, string>>;
type Repository = { readonly root: string };

function topic(committed: Files, changed: Files) {
  const repository = createGitRepository(committed, { baseRef: 'base' });
  fixtureGit(repository.root, ['checkout', '-q', '-b', 'topic']);
  writeFiles(repository.root, changed);
  return repository;
}

function wholeFix(repository: Repository, name: string, output: string | undefined) {
  const file = path.join(repository.root, name);
  const current = existsSync(file) ? readFileSync(file, 'utf8') : '';
  return output === undefined || output === current
    ? []
    : [{ ruleId: 'test/whole-file', line: 1, fix: { range: [0, current.length], text: output } }];
}

function eslintReply(repository: Repository, outputs: Files, fatal: readonly string[] = []) {
  const reported = [...new Set([...Object.keys(outputs), ...fatal])];
  return {
    status: 1,
    stdout: JSON.stringify(
      reported.map((name) => ({
        filePath: path.join(repository.root, name),
        messages: fatal.includes(name)
          ? [{ fatal: true, message: 'Parsing error' }]
          : wholeFix(repository, name, outputs[name]),
      })),
    ),
    stderr: '',
  };
}

function onlyGiven(repository: Repository, invocation: FixInvocation, reply: unknown): unknown {
  const stdout = fieldOf(reply, 'stdout');
  if (typeof stdout !== 'string' || !stdout.startsWith('[')) {
    return reply;
  }
  const given = new Set(
    invocation.args
      .filter((arg) => arg.startsWith('./'))
      .map((arg) => path.join(repository.root, arg)),
  );
  const kept = listOf(parseJson(stdout)).filter((result) => {
    const filePath = fieldOf(result, 'filePath');
    return typeof filePath === 'string' && (given.has(filePath) || !existsSync(filePath));
  });
  return { ...fieldsOf(reply), stdout: JSON.stringify(kept) };
}

async function fix(
  repository: Repository,
  eslint?: (invocation: FixInvocation) => unknown,
  extra: Partial<FixOptions> = {},
) {
  const operations: string[] = [];
  const result = await fixWorkingTree(
    fixOptions(repository.root, {
      ...extra,
      executeFixCommand: (invocation) => {
        const operation = operationOf(invocation);
        if (operation === 'knip-fix') {
          return { status: 0, stdout: '', stderr: '' };
        }
        operations.push(operation);
        if (operation !== 'eslint-fix') {
          return undefined;
        }
        if (eslint === undefined) {
          throw new TypeError('eslint is not a function');
        }
        return onlyGiven(repository, invocation, eslint(invocation));
      },
    }),
  );
  return { ...result, operations };
}

beforeAll(async () => {
  const repository = topic(
    { 'src/main/warm.ts': 'export const warm = 1;\n' },
    { 'src/main/warm.ts': 'export const warm = 2;\n' },
  );
  await fix(repository, () => eslintReply(repository, {}));
});

function suggestionReply(
  repository: Repository,
  name: string,
  messages: readonly object[],
  output?: string,
) {
  return {
    status: 1,
    stdout: JSON.stringify([
      {
        filePath: path.join(repository.root, name),
        ...(output === undefined ? {} : { output }),
        messages,
      },
    ]),
    stderr: '',
  };
}

function read(repository: Repository, name: string): string {
  return readFileSync(path.join(repository.root, name), 'utf8');
}

describe('fixTypeScript', () => {
  it('writes the ESLint output itself, keeping a CRLF file CRLF and its mode', async () => {
    const repository = topic(
      { 'src/a.ts': 'let a=1;\r\nexport { a };\r\n' },
      { 'src/a.ts': 'let a=2;\r\nexport { a };\r\n' },
    );
    chmodSync(path.join(repository.root, 'src/a.ts'), 0o640);
    const result = await fix(repository, () =>
      eslintReply(repository, { 'src/a.ts': 'const a=2;\r\n\nexport { a };\r\n' }),
    );

    expect(read(repository, 'src/a.ts')).toBe('const a=2;\r\n\r\nexport { a };\r\n');
    expect(statSync(path.join(repository.root, 'src/a.ts')).mode & 0o777).toBe(0o640);
    expect(result).toEqual({
      fixedFiles: ['src/a.ts'],
      toolErrors: [],
      notes: [
        'eslint --fix rewrote src/a.ts',
        'prettier left src/a.ts as is: already unformatted before your change',
      ],
      operations: ['eslint-fix', 'eslint-fix', 'prettier-fix', 'prettier-base-check'],
    });
  });
  it('leaves a file that changed while ESLint ran as it is', async () => {
    const repository = topic({}, { 'src/a.ts': 'let a = 1;\nexport { a };\n' });
    const result = await fix(repository, () => {
      writeFileSync(path.join(repository.root, 'src/a.ts'), 'let b = 2;\nexport { b };\n');
      return eslintReply(repository, { 'src/a.ts': 'const a = 1;\nexport { a };\n' });
    });

    expect(read(repository, 'src/a.ts')).toBe('let b = 2;\nexport { b };\n');
    expect(result.notes).toEqual(['--fix left src/a.ts as is: the file changed while --fix ran']);
    expect(result.toolErrors).toEqual([]);
  });
  it('reports an ESLint report that is not JSON as a tool error and still runs Prettier', async () => {
    const repository = topic({}, { 'src/a.ts': 'export const a=1\n' });
    const result = await fix(repository, () => ({ status: 0, stdout: 'not json', stderr: '' }));

    expect(read(repository, 'src/a.ts')).toBe('export const a = 1;\n');
    expect(result.toolErrors).toEqual([
      {
        tool: 'eslint-fix',
        snapshot: 'fix',
        message: `ESLint returned invalid JSON. ${linkSentence('fixersFail')}`,
      },
    ]);
    expect(result.notes).toEqual(['prettier rewrote src/a.ts']);
  });
  it('reports an ESLint report that is not a list of files as a tool error', async () => {
    const repository = topic({}, { 'src/a.ts': 'export const a=1\n' });
    const result = await fix(repository, () => ({
      status: 0,
      stdout: '{"results":[]}',
      stderr: '',
    }));

    expect(result.toolErrors).toEqual([
      {
        tool: 'eslint-fix',
        snapshot: 'fix',
        message: `ESLint returned an unexpected report: {"results":[]}. ${linkSentence('fixersFail')}`,
      },
    ]);
  });
  it('names symbolic links and files that are not UTF-8 once, and hands neither to a fixer', async () => {
    const repository = topic({ 'src/target.ts': 'export const t=1\n' }, {});
    symlinkSync('target.ts', path.join(repository.root, 'src/link.ts'));
    writeFileSync(
      path.join(repository.root, 'src/latin.ts'),
      Buffer.from([0x2f, 0x2f, 0xe9, 0x0a]),
    );
    const result = await fix(repository);

    expect(read(repository, 'src/target.ts')).toBe('export const t=1\n');
    expect(readFileSync(path.join(repository.root, 'src/latin.ts'))).toEqual(
      Buffer.from([0x2f, 0x2f, 0xe9, 0x0a]),
    );
    expect(result).toEqual({
      fixedFiles: [],
      toolErrors: [],
      notes: [
        '--fix left src/latin.ts as is: not UTF-8 text',
        '--fix left src/link.ts as is: symbolic links are not followed',
      ],
      operations: [],
    });
  });
  it('notes a file ESLint and Prettier cannot parse and still fixes the others', async () => {
    const repository = topic(
      {},
      { 'src/broken.ts': 'export const = ;\n', 'src/fine.ts': 'export let fine=1\n' },
    );
    const result = await fix(repository, () =>
      eslintReply(repository, { 'src/fine.ts': 'export const fine=1\n' }, ['src/broken.ts']),
    );

    expect(read(repository, 'src/broken.ts')).toBe('export const = ;\n');
    expect(read(repository, 'src/fine.ts')).toBe('export const fine = 1;\n');
    expect(result.toolErrors).toEqual([]);
    expect(result.notes).toEqual([
      'eslint --fix rewrote src/fine.ts',
      'eslint --fix could not parse src/broken.ts',
      'prettier rewrote src/fine.ts',
      'prettier could not parse src/broken.ts',
    ]);
  });
  it('fails the ESLint step without writing when ESLint reports a file it was not given', async () => {
    const repository = topic({}, { 'src/a.ts': 'let a = 1;\nexport { a };\n' });
    const result = await fix(repository, () =>
      eslintReply(repository, { 'src/other.ts': 'const other = 1;\n' }),
    );

    expect(read(repository, 'src/a.ts')).toBe('let a = 1;\nexport { a };\n');
    expect(result.toolErrors).toEqual([
      {
        tool: 'eslint-fix',
        snapshot: 'fix',
        message: `ESLint reported a file it was not given: ${path.join(repository.root, 'src/other.ts')}. ${linkSentence('fixersFail')}`,
      },
    ]);
  });
  it('counts a file deleted while ESLint ran as changed meanwhile, and Prettier as a tool error', async () => {
    const missingFile: unknown = expect.stringMatching(/^ENOENT: no such file or directory/u);
    const repository = topic({}, { 'src/a.ts': 'let a = 1;\nexport { a };\n' });
    const result = await fix(repository, () => {
      const reply = eslintReply(repository, { 'src/a.ts': 'const a = 1;\nexport { a };\n' });
      rmSync(path.join(repository.root, 'src/a.ts'));
      return reply;
    });

    expect(existsSync(path.join(repository.root, 'src/a.ts'))).toBe(false);
    expect(result).toEqual({
      fixedFiles: [],
      toolErrors: [
        {
          tool: 'prettier-fix',
          snapshot: 'fix',
          message: missingFile,
        },
      ],
      notes: ['--fix left src/a.ts as is: the file changed while --fix ran'],
      operations: ['eslint-fix'],
    });
  });
  it("formats with the project's own Prettier config when its precedence comes first", async () => {
    const repository = topic(
      { '.prettierrc.json': '{ "semi": false }\n' },
      { 'src/a.json': '{"a":1}\n', 'src/b.mjs': 'export const b=1;\n' },
    );
    const result = await fixWorkingTree(
      fixOptions(repository.root, {
        headPolicy: resolveHeadPolicy({
          tools: { prettier: { precedence: ['project', 'nitpicker'] } },
        }),
        config: { preset: 'javascript' },
        executeFixCommand: (invocation) =>
          operationOf(invocation) === 'eslint-fix' ? eslintReply(repository, {}) : undefined,
      }),
    );

    expect([read(repository, 'src/a.json'), read(repository, 'src/b.mjs')]).toEqual([
      '{ "a": 1 }\n',
      'export const b = 1\n',
    ]);
    expect(result.notes).toEqual(['prettier rewrote src/a.json, src/b.mjs']);
  });
  it("gives Prettier's output the line endings of the gate's endOfLine convention", async () => {
    const repository = topic({}, { 'src/a.json': '{"a":1}\r\n' });
    const result = await fix(repository);

    expect(read(repository, 'src/a.json')).toBe('{ "a": 1 }\n');
    expect(result.notes).toEqual(['prettier rewrote src/a.json']);
  });
  it('leaves a file alone that changed between formatting and writing', async () => {
    const repository = topic({}, { 'src/a.json': '{"a":1}\n' });
    const operations: string[] = [];
    const result = await fixWorkingTree(
      fixOptions(repository.root, {
        executeFixCommand: (invocation) => {
          operations.push(operationOf(invocation));
          writeFileSync(path.join(repository.root, 'src/a.json'), '{"b":2}\n');
          return {
            status: 0,
            stdout: JSON.stringify({ path: 'src/a.json', formatted: '{ "a": 1 }\n' }),
          };
        },
      }),
    );

    expect(read(repository, 'src/a.json')).toBe('{"b":2}\n');
    expect(operations).toEqual(['prettier-fix']);
    expect(result.notes).toEqual(['--fix left src/a.json as is: the file changed while --fix ran']);
  });

  describe('ESLint suggestions', () => {
    const source = 'export const a = o.hasOwnProperty(k);\nexport const b = Number.NaN === c;\n';
    const replacement = 'Object.prototype.hasOwnProperty.call(o, k)';
    const messages = [
      {
        ruleId: 'no-prototype-builtins',
        line: 1,
        suggestions: [{ fix: { range: [17, 36], text: replacement } }],
      },
      {
        ruleId: 'use-isnan',
        line: 2,
        suggestions: [{ fix: { range: [69, 74], text: 'x' } }],
      },
    ];

    it('applies a safe single suggestion on top of the ESLint output and lists the finding', async () => {
      const repository = topic({}, { 'src/a.ts': source });
      const result = await fix(repository, () => suggestionReply(repository, 'src/a.ts', messages));

      expect(read(repository, 'src/a.ts')).toBe(
        `export const a = ${replacement};\nexport const b = Number.NaN === c;\n`,
      );
      expect(result.fixedFindings).toEqual([
        'src/a.ts:1 eslint-lint/no-prototype-builtins (eslint-suggestion)',
      ]);
    });

    it('applies a review suggestion only when its rule is selected', async () => {
      const repository = topic({}, { 'src/a.ts': 'export const b = Number.NaN === c;\n' });
      const later = [
        { ...messages[1], line: 1, suggestions: [{ fix: { range: [17, 34], text: 'x' } }] },
      ];
      const result = await fix(repository, () => suggestionReply(repository, 'src/a.ts', later), {
        selectedRules: ['eslint-lint/use-isnan'],
      });

      expect(read(repository, 'src/a.ts')).toBe('export const b = x;\n');
      expect(result.fixedFindings).toEqual([
        'src/a.ts:1 eslint-lint/use-isnan (eslint-suggestion)',
      ]);
    });
  });

  it('applies the suggestion of a selected rule from an unfixed report and nothing else', async () => {
    const repository = topic({}, { 'src/a.ts': 'export const f = (n?: number) => n || 10;\n' });
    const arguments_: (readonly string[])[] = [];
    const result = await fixWorkingTree(
      fixOptions(repository.root, {
        selectedRules: ['eslint-lint/nitpicker/no-falsy-default'],
        executeFixCommand: (invocation) => {
          if (operationOf(invocation) !== 'eslint-fix') {
            return undefined;
          }
          arguments_.push(invocation.args);
          return {
            status: 1,
            stderr: '',
            stdout: JSON.stringify([
              {
                filePath: path.join(repository.root, 'src/a.ts'),
                messages: [
                  { ruleId: 'nitpicker/no-comments', fix: { range: [0, 6], text: '' } },
                  {
                    ruleId: 'nitpicker/no-falsy-default',
                    suggestions: [{ fix: { range: [35, 37], text: '??' } }],
                  },
                ],
              },
            ]),
          };
        },
      }),
    );

    expect(read(repository, 'src/a.ts')).toBe('export const f = (n?: number) => n ?? 10;\n');
    expect(arguments_).toHaveLength(2);
    expect(arguments_.flat()).not.toContain('--fix-dry-run');
    expect(
      (result.notes ?? []).some((note) => note.includes('eslint --fix rewrote src/a.ts')),
    ).toBe(true);
  });
  it('never applies a suggestion when no rule is selected', async () => {
    const repository = topic({}, { 'src/a.ts': 'export const f = (n?: number) => n || 10;\n' });
    const arguments_: (readonly string[])[] = [];
    await fixWorkingTree(
      fixOptions(repository.root, {
        executeFixCommand: (invocation) => {
          if (operationOf(invocation) === 'eslint-fix') {
            arguments_.push(invocation.args);
          }
          return operationOf(invocation) === 'eslint-fix' ? eslintReply(repository, {}) : undefined;
        },
      }),
    );

    expect(arguments_[0]?.filter((argument) => argument.startsWith('--fix'))).toEqual([]);
    expect(read(repository, 'src/a.ts')).toBe('export const f = (n?: number) => n || 10;\n');
  });
});
