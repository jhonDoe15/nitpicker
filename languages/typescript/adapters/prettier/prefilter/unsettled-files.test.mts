import path from 'node:path';
import { check, type Options } from 'prettier';
import { describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { settledFiles } from './settled-files.mts';
import { unsettledFiles } from './unsettled-files.mts';

const project = scratchTrees('nitpicker-prettier-prefilter-');
const CONFIG = 'prettier.json';
const OPTIONS: Options = { singleQuote: true, trailingComma: 'all', printWidth: 100 };
const POLICY = JSON.stringify(OPTIONS);

function unsettled(files: Readonly<Record<string, string>>, config = POLICY) {
  const projectRoot = project({ [CONFIG]: config, ...files });
  return unsettledFiles({
    projectRoot,
    liveProjectRoot: PACKAGE_ROOT,
    configPath: path.join(projectRoot, CONFIG),
    environment: process.env,
    files: Object.keys(files).filter((file) => !path.basename(file).startsWith('.')),
  });
}

async function rejectedByPrettier(files: Readonly<Record<string, string>>): Promise<string[]> {
  const checked = await Promise.all(
    Object.entries(files).map(async ([filepath, text]) => ({
      filepath,
      isFormatted: await check(text, { ...OPTIONS, filepath }),
    })),
  );
  return checked.filter(({ isFormatted }) => !isFormatted).map(({ filepath }) => filepath);
}

const FORMATTED = "const a = { b: 'c' };\n";
const NEGATED = `if (\n  !(\n    ${'a'.repeat(50)} &&\n    ${'b'.repeat(50)}\n  )\n) {\n  c();\n}\n`;
const scripts = {
  'formatted.ts': FORMATTED,
  'ignored.ts': 'const a  = 1\n',
  'nested/[id].tsx': 'const a = <p   id="x">a</p>;\n',
  'nested/semi.ts': 'const a = 1\n',
  'oxfmt-directive.ts': '// oxfmt-ignore\nconst a   =   1;\n',
  'prettier-directive.ts': '// prettier-ignore\nconst a   =   1;\n',
  'css.ts': 'const c = css`\n  color:red;\n`;\n',
  'html.ts': 'const h = html`<div   class="x"><p>a</p></div>`;\n',
  'no-last-line.ts': 'const a = 1;',
  'windows.ts': 'const a = 1;\r\n',
  'negated.ts': NEGATED,
  'quotes.mts': 'const a = "b";\n',
  'commas.cts': 'f(a,b);\n',
  'short-union.ts':
    "type A =\n  | { readonly kind: 'a'; readonly text: string }\n  | { readonly kind: 'b' };\n",
  'infer.ts': 'type A<T> = T extends [string & (infer U)] ? U : never;\n',
  'dotted-base.ts': `interface ${'A'.repeat(40)}<\n  T,\n> extends ${'B'.repeat(10)}.Bases.${'C'.repeat(40)}<T> {}\n`,
  'commented-union.ts': `type A =\n  | '${'a'.repeat(40)}'\n  | '${'b'.repeat(40)}'; // ${'c'.repeat(20)}\n`,
  'cast.tsx': 'export const Card = () => <span>{/** @type {x} */ (1)}</span>;\n',
  'class-element.tsx': 'class K {\n  x = <p id="x" />;\n}\n',
};

describe('the files left to Prettier', () => {
  it('hold every script that Prettier would change', async () => {
    const listed = unsettled({
      ...scripts,
      'long-union.ts': `type A =\n  | '${'a'.repeat(50)}'\n  | '${'b'.repeat(50)}';\n`,
      '.gitignore': 'ignored.ts\n',
      'nested/.prettierrc': '{"semi":false}\n',
      '.editorconfig': 'root = true\n[*]\nindent_style = tab\nmax_line_length = 20\n',
    });
    const rejected = await rejectedByPrettier(scripts);

    expect(rejected).toHaveLength(17);
    expect(rejected.filter((file) => listed?.includes(file) !== true)).toEqual([]);
    expect(listed).not.toContain('formatted.ts');
    expect(listed).not.toContain('long-union.ts');
  });

  it('hold a file that is of another kind, and the data Prettier prints another way', () => {
    const listed = unsettled({
      'a.ts': FORMATTED,
      'package-lock.json': '{ "a":1}\n',
      'b.yaml': 'a:  1\n',
      'c.yml': 'a: 1\n',
      'd.md': '# a\n',
    });

    expect(listed).toEqual(['b.yaml', 'd.md', 'package-lock.json']);
  });

  it('hold a script that does not parse', () => {
    expect(unsettled({ 'a.ts': 'const = ;\n', 'b.ts': FORMATTED })).toEqual(['a.ts']);
  });

  it('hold JSON only when Prettier would change it', () => {
    const files = {
      'a.json': '{ "a": 1 }\n',
      'b.json': '{ "a":1}\n',
      'c.json': '{\n\t"a": 1\n}\n',
    };

    expect(unsettled(files)).toEqual(['b.json', 'c.json']);
    expect(unsettled(files, '{"useTabs":true}')).toEqual(['a.json', 'b.json', 'c.json']);
  });

  it.each([
    ['the policy has an option the engine may not know', { 'a.ts': FORMATTED }, '{"plugins":[]}'],
    ['a file name reads as an option', { '-a.ts': FORMATTED }, POLICY],
  ])('are not known when %s', (_name, files, config) => {
    expect(unsettled(files, config)).toBeUndefined();
  });
});

describe('the files settled under their own options', () => {
  it('are judged each by the options it has', () => {
    const files = { 'a.ts': 'const a = "a";\n', 'b.ts': 'const b = "b";\n', 'c.ts': FORMATTED };
    const optioned = (file: string, options: Options) => ({
      file,
      prettierConfig: JSON.stringify(options),
    });

    const settled = settledFiles({
      projectRoot: project(files),
      environment: process.env,
      files: [
        optioned('a.ts', { singleQuote: false }),
        optioned('b.ts', OPTIONS),
        optioned('c.ts', { ...OPTIONS, plugins: [] }),
      ],
    });

    expect([...(settled ?? [])]).toEqual(['a.ts']);
  });
});
