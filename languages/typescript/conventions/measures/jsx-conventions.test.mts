import * as prettier from 'prettier';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { JSX_CONVENTIONS } from './jsx-conventions.mts';
import { prettierConventionOptions } from '../prettier-conventions.mts';
import { measureOf } from './test-support/convention-lookup.mts';
import { detectorFor } from './test-support/detect-files.mts';
import { evidenceIn } from './test-support/evidence-in.mts';

const MEASURES: Readonly<Record<string, string>> = {
  'prettier.jsxQuotes': 'jsx-quotes',
  'prettier.bracketSameLine': 'jsx-brackets',
};

function followed(id: string, text: string, file: string): string | undefined {
  return evidenceIn(MEASURES[id] ?? id, text, file)[0];
}

const source = `export function Card({ item, onSelect }) {
  return (
    <section className="card" data-kind="primary">
      <Button type="button" variant="outline" disabled={item.locked} onClick={() => onSelect(item.id)}>
        Select this item from the list of cards
      </Button>
      <img src={item.image} alt="Preview of the selected item" width="320" height="240" loading="lazy" />
      <Link to="/items" title="All items" className="card-link" activeClassName="card-link-active">
        Back
      </Link>
    </section>
  );
}
`;

function formatted(options: prettier.Options): Promise<string> {
  return prettier.format(source, {
    parser: 'babel',
    singleQuote: true,
    printWidth: 80,
    ...options,
  });
}

describe('JSX conventions', () => {
  for (const convention of JSX_CONVENTIONS) {
    for (const option of convention.options) {
      it(`reads ${convention.id} = ${option} from code Prettier formatted that way`, async () => {
        const text = await formatted(prettierConventionOptions({ [convention.id]: option }));

        expect(followed(convention.id, text, 'a.jsx')).toBe(option);
      });
    }
  }

  it('maps the choices to Prettier options', () => {
    expect(
      prettierConventionOptions({
        'prettier.jsxQuotes': 'single',
        'prettier.bracketSameLine': 'sameLine',
      }),
    ).toEqual({ jsxSingleQuote: true, bracketSameLine: true });
  });

  it.each([
    [
      'prettier.jsxQuotes',
      '<a href="x" rel="y">y</a>;\n<b title="it\'s" id=\'z\'>y</b>;\n',
      'double',
    ],
    ['prettier.jsxQuotes', '<a title={"x"} data-a=\'q"r\'>y</a>;\n', undefined],
    ['prettier.jsxQuotes', 'const a = "x";\nlet b="y";\nf(c = "z");\n', undefined],
    [
      'prettier.jsxQuotes',
      'const s = \'<a href="x" id="y">\';\nconst t = "<b c=\'d\'>";\n',
      undefined,
    ],
    ['prettier.jsxQuotes', 'const t = `<a href="x" id="y">`;\nconst u = <i />;\n', undefined],
    ['prettier.jsxQuotes', '// <a href="x">\n/* <b c="d"> */\nconst a = 1;\n', undefined],
    ['prettier.jsxQuotes', "<a href='x' id='y'>z</a>;\n", 'single'],
    ['prettier.jsxQuotes', '<a href="x" id=\'y\'>z</a>;\n', undefined],
    ['prettier.jsxQuotes', 'export const value = 1;\n', undefined],
    ['prettier.bracketSameLine', '<A\n  b="1"\n  c="2"\n/>;\n', undefined],
    ['prettier.bracketSameLine', '<A\n  b="1"\n  c={2}\n>\n  x\n</A>;\n', 'newLine'],
    ['prettier.bracketSameLine', '<A\n  b="1"\n  c={2}>\n  x\n</A>;\n', 'sameLine'],
    ['prettier.bracketSameLine', '<A\n  {...props}>\n  x\n</A>;\n', 'sameLine'],
    ['prettier.bracketSameLine', '<A b="1" c={2}>\n  x\n</A>;\n', undefined],
    ['prettier.bracketSameLine', '<A>\n  x\n</A>;\n', undefined],
    [
      'prettier.bracketSameLine',
      '<A\n  b="1"\n  style={{\n    c: 1,\n  }}>\n  x\n</A>;\n',
      'sameLine',
    ],
    [
      'prettier.bracketSameLine',
      '<A\n  b="1"\n  style={{\n    c: 1,\n  }}\n>\n  x\n</A>;\n',
      'newLine',
    ],
    [
      'prettier.bracketSameLine',
      'type T = Map<\n  string,\n  number\n>;\nconst a = b > c;\n',
      undefined,
    ],
    ['prettier.bracketSameLine', 'f(\n  a=1,\n  b,\n);\nx = y =>\n  y;\n', undefined],
    ['prettier.bracketSameLine', '<A\n  b="1"\n  onClick={() => run()}>\n  x\n</A>;\n', 'sameLine'],
  ])('%s on %j, in the engine and in Node', (id, text, expected) => {
    expect(followed(id, text, 'a.tsx')).toBe(expected);
    expect(measureOf(JSX_CONVENTIONS, id)(text, 'a.tsx')).toBe(expected);
  });
});

describe('detecting the JSX conventions of a project', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  const tag = "<A\n  b='1'\n  c={2}>\n  x\n</A>;\n";
  const cases = [
    ['prettier.jsxQuotes', 'single'],
    ['prettier.bracketSameLine', 'sameLine'],
  ] as const;

  function detected(id: string, text: string): unknown {
    const convention = JSX_CONVENTIONS.find((found) => found.id === id);
    return convention === undefined ? undefined : detectorFor(convention)({ 'a.tsx': text }).choice;
  }

  it.each(cases)('takes %s from the engine when it answers', (id, expected) => {
    expect(detected(id, tag)).toBe(expected);
  });

  it('does not ask the engine about a file without markup', () => {
    expect(detected('prettier.jsxQuotes', 'export const value = 1;\n')).toBe('double');
  });

  it.each(cases)('reads %s with the engine switched off', (id, expected) => {
    vi.stubEnv('NITPICKER_ENGINE', 'off');

    expect(detected(id, tag)).toBe(expected);
  });

  it.each(cases)('reads %s from a file with a syntax error', (id, expected) => {
    expect(detected(id, `${tag}const = ;\n`)).toBe(expected);
  });
});
