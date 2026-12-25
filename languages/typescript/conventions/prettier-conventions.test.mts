import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import * as prettier from 'prettier';
import { describe, expect, it, vi } from 'vitest';
import { usesLayeredPrettier } from '../preset/head-policy.mts';
import { validateConventions } from '../../../shared/conventions/settings.mts';
import { layeredPrettierOptions } from '../adapters/prettier/prettier-layers.mts';
import { PRETTIER_CONVENTIONS, prettierConventionOptions } from './prettier-conventions.mts';
import { measureOf } from './measures/test-support/convention-lookup.mts';

function helper(index: number): string {
  return `
export function describeOrder${String(index)}(order, customer, warehouse) {
  const lines = order.items.map((item) => formatLine(item.sku, item.quantity, item.unitPrice, customer.currency));
  const summary = { id: order.id, customer: customer.name, warehouse: warehouse.code, total: totalOf(lines) };
  const shipping = selectShippingOption(order.destination, warehouse.region, customer.membershipLevel);
  const notice = shipping.delayed ? buildNotice('delayed', order.id, shipping.expectedDate) : undefined;
  if (summary.total > customer.creditLimit) {
    reportOverLimit(order.id, customer.id, summary.total - customer.creditLimit, warehouse.code);
  }
  return [summary, shipping, notice, lines.filter((line) => line.quantity > 0).map((line) => line.text)];
}
`;
}
const source = `import { formatLine, totalOf } from './lines.mjs';
import { buildNotice, reportOverLimit, selectShippingOption } from "./shipping.mjs";

${Array.from({ length: 6 }, (_, index) => helper(index)).join('')}`;

function formatted(options: prettier.Options): Promise<string> {
  return prettier.format(source, {
    parser: 'babel',
    singleQuote: true,
    trailingComma: 'all',
    printWidth: 100,
    ...options,
  });
}

describe('Prettier conventions', () => {
  for (const convention of PRETTIER_CONVENTIONS) {
    for (const option of convention.options) {
      it(`reads ${convention.id} = ${option} from code Prettier formatted that way`, async () => {
        const text = await formatted(prettierConventionOptions({ [convention.id]: option }));

        expect(measureOf(PRETTIER_CONVENTIONS, convention.id)(text)).toBe(option);
      });
    }
  }

  it('maps the chosen conventions to Prettier options', () => {
    expect(
      prettierConventionOptions({
        'prettier.quotes': 'double',
        'prettier.semicolons': 'never',
        'prettier.indentation': 'tab',
        'prettier.printWidth': '120',
        'prettier.trailingCommas': 'es5',
        'prettier.arrowParens': 'avoid',
        'prettier.bracketSpacing': 'tight',
        'prettier.endOfLine': 'crlf',
      }),
    ).toEqual({
      singleQuote: false,
      semi: false,
      useTabs: true,
      printWidth: 120,
      trailingComma: 'es5',
      arrowParens: 'avoid',
      bracketSpacing: false,
      endOfLine: 'crlf',
    });
    expect(prettierConventionOptions({ 'prettier.indentation': '4' })).toEqual({
      useTabs: false,
      tabWidth: 4,
    });
  });

  it('reads an annotated return type as no evidence about arrow parameters', () => {
    expect(
      measureOf(
        PRETTIER_CONVENTIONS,
        'prettier.arrowParens',
      )('const a = (a: A): Result => a;\nconst b = (): void => b;\nf((item) => item);\n'),
    ).toBe('always');
  });

  it('formats code files with the project conventions on top of the nitpicker policy', async () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-prettier-policy-'));
    try {
      await withConventions(directory, { 'prettier.quotes': 'double' }, async () => {
        expect(usesLayeredPrettier()).toBe(true);
        expect(await optionsFor(directory, 'a.ts', ['nitpicker'])).toEqual({
          singleQuote: false,
          semi: true,
          printWidth: 100,
        });
        expect(await optionsFor(directory, 'package.json', ['nitpicker'])).toEqual({
          singleQuote: true,
          semi: true,
          printWidth: 100,
        });
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
    expect(usesLayeredPrettier({})).toBe(false);
  });

  it('accepts a pinned print width of any number of columns', () => {
    function validate(width: string): () => void {
      return () => {
        validateConventions({ 'prettier.printWidth': width }, PRETTIER_CONVENTIONS);
      };
    }

    expect(validate('110')).not.toThrow();
    expect(validate('wide')).toThrow(
      '"conventions.prettier.printWidth" must be one of: "80", "100", "120", or another number of columns',
    );
    expect(prettierConventionOptions({ 'prettier.printWidth': '110' })).toEqual({
      printWidth: 110,
    });
  });

  it('lets the project config override only the options it sets, conventions fill the rest', async () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-prettier-project-'));
    writeFileSync(path.join(directory, '.prettierrc.json'), JSON.stringify({ semi: false }));
    try {
      await withConventions(directory, { 'prettier.quotes': 'double' }, async () => {
        expect(await optionsFor(directory, 'a.ts', ['project', 'nitpicker'])).toEqual({
          singleQuote: false,
          semi: false,
          printWidth: 100,
        });
        expect(await optionsFor(directory, 'a.ts', ['nitpicker', 'project'])).toEqual({
          singleQuote: false,
          semi: true,
          printWidth: 100,
        });
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it('fills the options a project-only config leaves unset with the followed conventions', async () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-prettier-project-only-'));
    writeFileSync(path.join(directory, '.prettierrc.json'), JSON.stringify({ semi: false }));
    try {
      await withConventions(directory, { 'prettier.quotes': 'double' }, async () => {
        expect(await optionsFor(directory, 'a.ts', ['project'])).toEqual({
          singleQuote: false,
          semi: false,
          useTabs: false,
          tabWidth: 2,
          printWidth: 100,
          trailingComma: 'all',
          arrowParens: 'always',
          bracketSpacing: true,
          endOfLine: 'lf',
          jsxSingleQuote: false,
          bracketSameLine: false,
        });
        expect(await optionsFor(directory, 'data.json', ['project'])).toEqual({
          semi: false,
          useTabs: false,
          tabWidth: 2,
        });
      });
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });
});

function optionsFor(directory: string, relativePath: string, precedence: readonly string[]) {
  return layeredPrettierOptions(prettier, {
    precedence,
    policyOptions: { singleQuote: true, semi: true, printWidth: 100 },
    liveProjectRoot: directory,
    relativePath,
  });
}

async function withConventions(
  directory: string,
  conventions: Readonly<Record<string, string>>,
  run: () => Promise<void>,
) {
  const policyFile = path.join(directory, 'policy.json');
  writeFileSync(policyFile, JSON.stringify({ conventions }));
  vi.stubEnv('NITPICKER_POLICY', policyFile);
  try {
    await run();
  } finally {
    vi.unstubAllEnvs();
  }
}
