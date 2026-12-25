import { describe, expect, it } from 'vitest';
import type { ReportEntry } from '../../../../../shared/values/findings.mts';
import { bareReport } from '../../test-support/bare-report.mts';
import { renderConsoleSummary } from '../../summary.mts';

const DIAGNOSTICS = 'reports/quality/diff/report.txt';
const ROUTE_HINT =
  '  If a finding is right as it is, the full diagnostics hold the exception to add, after "If this is intended".';
const PRICE = { name: 'price', startLine: 3, endLine: 20 };
const TOTAL = { name: 'total', startLine: 30, endLine: 40 };

type Spec = Partial<Readonly<Record<string, unknown>>> & { readonly line?: number };

function finding(
  tool: string,
  rule: string,
  message: string,
  { line, ...rest }: Spec = {},
): ReportEntry {
  return {
    tool,
    rule,
    path: 'src/a.ts',
    message,
    classification: 'enforceable',
    ...(line === undefined ? {} : { location: { line } }),
    ...rest,
  };
}

function summary(newFindings: readonly ReportEntry[], length: 'short' | 'whole' = 'short'): string {
  return renderConsoleSummary(bareReport({ newFindings }), {
    color: false,
    details: false,
    length,
    diagnosticsPath: DIAGNOSTICS,
  });
}

function places(
  newFindings: readonly ReportEntry[],
  length: 'short' | 'whole' = 'short',
): string[] {
  return summary(newFindings, length)
    .split('\n')
    .slice(3, -2)
    .filter((line) => !line.startsWith('  by area:'));
}

function survivor(line: number, spec: Spec = {}): ReportEntry {
  return finding(
    'mutation',
    'mutant-survived',
    `Survived Op at column 3: replacing \`a + ${String(line)}\` with \`a - ${String(line)}\` fails no test. Add an assertion that would.`,
    { line, ...spec },
  );
}

function unreached(line: number, spec: Spec = {}): ReportEntry {
  return finding(
    'mutation',
    'mutant-nocoverage',
    'NoCoverage Op at column 3: no test runs this code. Add a test that reaches it.',
    { line, ...spec },
  );
}

const MAGIC = 'Name it with a constant.';

function magic(line: number, value: string, spec: Spec = {}): ReportEntry {
  return finding(
    'eslint-lint',
    'nitpicker/no-magic-numbers',
    `No magic number: ${value}. ${MAGIC}`,
    {
      line,
      ...spec,
    },
  );
}

describe('the console summary by place', () => {
  it('puts what a function needs in its code, tests and style under one heading', () => {
    const lines = places([
      magic(5, '3', { enclosingFunction: PRICE }),
      finding('coverage', 'changed-branch-coverage', 'Not taken: the else at 7:3. Test it.', {
        line: 7,
        enclosingFunction: PRICE,
      }),
      finding('prettier-format', 'prettier/prettier', 'Not formatted.', {
        line: 9,
        enclosingFunction: PRICE,
      }),
      magic(33, '4', { enclosingFunction: TOTAL }),
      finding('dead-code', 'files', 'Unused file.'),
    ]);

    expect(lines).toEqual([
      '  src/a.ts',
      '    Unused file. [dead-code/files]',
      '    price (lines 3-20)',
      `      line 5: No magic number: 3. ${MAGIC} [eslint-lint/nitpicker/no-magic-numbers]`,
      '      Tests:',
      '        line 7: Not taken: the else at 7:3. Test it. [coverage/changed-branch-coverage]',
      '      Style:',
      '        line 9: Not formatted. [prettier-format/prettier/prettier]',
      '    total (lines 30-40)',
      '      line 33: No magic number: 4. [eslint-lint/nitpicker/no-magic-numbers]',
    ]);
  });

  it('joins the lines of equal findings, counts those without a line and repeats a short advice', () => {
    const lines = places([
      finding('lint', 'r', 'Bad. Write it so.', { line: 9 }),
      finding('lint', 'r', 'Bad. Write it so.', { line: 4 }),
      finding('lint', 'r', 'Bad. Write it so.', { path: 'src/b.ts' }),
      finding('lint', 'r', 'Bad. Write it so.', { path: 'src/b.ts' }),
    ]);

    expect(lines).toEqual([
      '  src/a.ts',
      '    lines 4, 9: Bad. Write it so. [lint/r]',
      '  src/b.ts',
      '    (2 times) Bad. [lint/r]',
    ]);
  });

  it('names the first sentence of an advice it already gave when nothing else is left to say', () => {
    const lines = places([
      finding('lint', 'r', 'Bad. Write it so.', { line: 4 }),
      finding('lint', 'r', 'Bad. Write it so.', { line: 1, path: 'src/b.ts' }),
    ]);

    expect(lines.at(-1)).toBe('    line 1: Bad. [lint/r]');
  });

  it('prints the size and complexity findings of one function as one entry', () => {
    const own = { line: 3, enclosingFunction: PRICE };
    const lines = places([
      finding(
        'structure',
        'function-lines-limit',
        'price has 60 lines; limit is 50. Split it.',
        own,
      ),
      finding(
        'crap',
        'crap-score-limit',
        'price has CRAP 9.27; score must be below 9. Split it.',
        own,
      ),
      finding('structure', 'function-parameters-limit', 'price has 5 parameters; limit is 3.', own),
    ]);

    expect(lines).toEqual([
      '  src/a.ts',
      '    price (lines 3-20)',
      '      line 3: Too big or too branchy; splitting it up helps with all of these: price has CRAP 9.27; score must be below 9. price has 60 lines; limit is 50. Split it. [crap/crap-score-limit, structure/function-lines-limit]',
      '      line 3: price has 5 parameters; limit is 3. [structure/function-parameters-limit]',
    ]);
  });

  it('keeps one size finding and size findings outside a function as they are', () => {
    const limit = finding('structure', 'function-lines-limit', 'price has 60 lines. Split it.', {
      line: 3,
      enclosingFunction: PRICE,
    });
    const crap = finding('crap', 'crap-score-limit', 'total has CRAP 30. Test it.', { line: 30 });

    expect(places([limit, crap])).toEqual([
      '  src/a.ts',
      '    line 30: total has CRAP 30. Test it. [crap/crap-score-limit]',
      '    price (lines 3-20)',
      '      line 3: price has 60 lines. Split it. [structure/function-lines-limit]',
    ]);
  });

  it('keeps the size findings of two functions inside one callback apart', () => {
    const span = { enclosingFunction: { name: '<anonymous>', startLine: 1, endLine: 90 } };
    const sized = (name: string, line: number) => [
      finding('structure', 'function-lines-limit', `${name} has 60 lines.`, { line, ...span }),
      finding('lint', 'complexity', `${name} has complexity 20.`, { line, ...span }),
    ];
    const lines = places([...sized('first', 5), ...sized('second', 70)]);

    expect(lines.slice(2).map((line) => line.split(' [')[0])).toEqual([
      '      line 5: Too big or too branchy; splitting it up helps with all of these: first has complexity 20. first has 60 lines.',
      '      line 70: Too big or too branchy; splitting it up helps with all of these: second has complexity 20. second has 60 lines.',
    ]);
  });

  it('repeats no advice, but prints advice that only a later function gets', () => {
    const sized = (name: string, line: number, advice: string) => [
      finding('structure', 'function-lines-limit', `${name} has 60 lines. Split it. ${advice}`, {
        line,
        enclosingFunction: { name, startLine: line, endLine: line + 9 },
      }),
      finding('crap', 'crap-score-limit', `${name} has CRAP 30.`, {
        line,
        enclosingFunction: { name, startLine: line, endLine: line + 9 },
      }),
    ];
    const lines = places([...sized('first', 5, 'One.'), ...sized('second', 30, 'Two.')]);

    expect(lines.at(-1)).toBe(
      '      line 30: Too big or too branchy; splitting it up helps with all of these: second has CRAP 30. second has 60 lines. Two. [crap/crap-score-limit, structure/function-lines-limit]',
    );
  });

  it('names a function without a name a callback, and one line as one line', () => {
    const span = { name: '<anonymous>', startLine: 5, endLine: 5 };

    expect(places([magic(5, '3', { enclosingFunction: span })])[1]).toBe('    callback (line 5)');
  });

  it('says once where the exception for a finding is', () => {
    const routed =
      'Bad. If this is intended, add {"rule":"r","paths":["src/a.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.';

    expect(places([finding('lint', 'r', routed), finding('lint', 's', routed)])).toEqual([
      '  src/a.ts',
      '    Bad. [lint/r]',
      '    Bad. [lint/s]',
      ROUTE_HINT,
    ]);
  });

  it('does not end a sentence at an abbreviation', () => {
    const lines = places([
      finding('lint', 'r', 'Use one e.g. A. Then stop.', { line: 1 }),
      finding('lint', 'r', 'Use one e.g. B. Then stop.', { line: 2 }),
    ]);

    expect(lines.slice(1)).toEqual([
      '    line 1: Use one e.g. A. Then stop. [lint/r]',
      '    line 2: Use one e.g. B. [lint/r]',
    ]);
  });
});

describe('mutants in the console summary by place', () => {
  const ADVICE =
    'Assert the exact result, with a value at each boundary. If no input can tell a change apart, simplify the code.';

  it('prints each mutant in full when the report has three or fewer', () => {
    expect(places([5, 6].map((line) => survivor(line)))).toEqual([
      '  src/a.ts',
      '    Tests:',
      '      line 5: Survived Op at column 3: replacing `a + 5` with `a - 5` fails no test. Add an assertion that would. [mutation/mutant-survived]',
      '      line 6: Survived Op at column 3: replacing `a + 6` with `a - 6` fails no test. [mutation/mutant-survived]',
    ]);
  });

  it('prints a change whose code holds the end of a sentence in full', () => {
    const lines = places([
      survivor(5),
      survivor(6, {
        message:
          'Survived Op at column 3: replacing `user ? user.name : guest` with `false` fails no test. Add an assertion that would.',
      }),
    ]);

    expect(lines.at(-1)).toBe(
      '      line 6: Survived Op at column 3: replacing `user ? user.name : guest` with `false` fails no test. [mutation/mutant-survived]',
    );
  });

  it('gives the advice of a counted row after a mutant that was printed in full', () => {
    const lines = places([
      survivor(5, { enclosingFunction: PRICE }),
      ...[31, 32, 33].map((line) => survivor(line, { enclosingFunction: TOTAL })),
    ]);

    expect(lines.at(-1)?.split('. ').slice(1).join('. ')).toBe(
      `${ADVICE} [mutation/mutant-survived]`,
    );
  });

  it('counts the mutants of a function, with three examples', () => {
    const own = { enclosingFunction: PRICE };
    const mutants = [9, 5, 6, 7].map((line) => survivor(line, own));

    expect(places([...mutants, unreached(12, own), unreached(14, own)]).slice(3)).toEqual([
      `        lines 5-9: 4 changes to this code fail no test, for example line 5 \`a + 5\` with \`a - 5\`; line 6 \`a + 6\` with \`a - 6\`; line 7 \`a + 7\` with \`a - 7\`. ${ADVICE} [mutation/mutant-survived]`,
      '        lines 12-14: No test runs this code (2 mutants). Add a test that reaches it. [mutation/mutant-nocoverage]',
    ]);
  });

  it('gives no example when the messages describe no short change', () => {
    const own = { enclosingFunction: PRICE, message: 'Survived.' };

    expect(places([5, 5, 5, 5].map((line) => survivor(line, own))).at(-1)).toBe(
      `        line 5: 4 changes to this code fail no test. ${ADVICE} [mutation/mutant-survived]`,
    );
  });

  it('names no line for a mutant that has none', () => {
    const { location: _location, ...unplaced } = survivor(5);

    expect(places([unplaced]).at(-1)).toBe(
      '      Survived Op at column 3: replacing `a + 5` with `a - 5` fails no test. Add an assertion that would. [mutation/mutant-survived]',
    );
  });

  it('counts them per symbol where the functions of a file are not known', () => {
    const lines = places([
      ...[1, 2].map((line) => survivor(line, { symbol: 'Cart#total(I)I' })),
      ...[8, 9].map((line) => survivor(line, { symbol: 'Cart#tax(I)I' })),
      unreached(20),
    ]);

    expect(lines.slice(2).map((line) => line.trim().split(' fail')[0])).toEqual([
      'lines 1-2: Cart#total: 2 changes to this code',
      'lines 8-9: Cart#tax: 2 changes to this code',
      'line 20: NoCoverage Op at column 3: no test runs this code. Add a test that reaches it. [mutation/mutant-nocoverage]',
    ]);
  });
});

describe('a console summary that is too long', () => {
  const filler = 'x'.repeat(300);

  function crowded(path: string, count: number, span = PRICE): ReportEntry[] {
    return Array.from({ length: count }, (_, index) =>
      finding('lint', `r${String(index)}`, `${filler}.`, {
        path,
        line: span.startLine + index,
        enclosingFunction: span,
      }),
    );
  }

  it('prints the places with the most to change and names the rest with the command that prints it', () => {
    const lines = places([
      ...crowded('src/small.ts', 2),
      ...crowded('src/large.ts', 15),
      ...crowded('src/middle.ts', 9),
      ...crowded('src/middle.ts', 5, TOTAL),
    ]);

    expect(lines[0]).toBe('  src/large.ts');
    expect(lines.filter((line) => line === '  src/small.ts')).toHaveLength(1);
    expect(lines.slice(-2)).toEqual([
      "  Not shown, to keep this report short: 14 more. Print a file's findings with: npx nitpicker show --path <file>",
      '    src/middle.ts: 14 in price (lines 3-20), total (lines 30-40)',
    ]);
    expect(lines.join('\n').length).toBeLessThan(8000);
  });

  it('cuts a place that is too long on its own and says so', () => {
    const lines = places(crowded('src/large.ts', 40));

    expect(lines.filter((line) => line.includes(filler)).length).toBeGreaterThan(10);
    const shown = lines.filter((line) => line.includes(filler)).length;
    expect(lines.slice(-3)).toEqual([
      `      … ${String(40 - shown)} more findings here`,
      `  Not shown, to keep this report short: ${String(40 - shown)} more. Print a file's findings with: npx nitpicker show --path <file>`,
      `    src/large.ts: ${String(40 - shown)} in price (lines 3-20)`,
    ]);
  });

  it('shortens a finding that is too long and still prints the others', () => {
    const lines = places([
      ...[1, 2].map((line) =>
        finding('lint', `long${String(line)}`, 'y'.repeat(9000), { path: 'src/big.ts', line }),
      ),
      ...crowded('src/small.ts', 1),
    ]);

    expect(lines.map((line) => line.replace(/[xy]{50,}/u, '…'))).toEqual([
      '  src/big.ts',
      '    line 1: …… (cut short) [lint/long1]',
      '    line 2: …… (cut short) [lint/long2]',
      '  src/small.ts',
      '    price (lines 3-20)',
      '      line 3: …. [lint/r0]',
    ]);
  });

  it.each(['short', 'a/long/folder/name/that/goes/on/'.repeat(6)])(
    'stays within its length whatever the paths, and accounts for every finding: %s',
    (folder) => {
      const findings = Array.from({ length: 60 }, (_, index) =>
        crowded(`${folder}/${String(index)}.ts`, 3, { ...PRICE, name: `calculate${folder}` }),
      ).flat();
      const text = summary(findings);
      const hidden = Number(/report short: (?<count>\d+) more/u.exec(text)?.groups?.['count']);

      expect(text.length).toBeLessThan(8300);
      expect(text.split(filler).length - 1 + hidden).toBe(180);
    },
  );

  it('counts one finding that is cut as one, and names four functions of a file', () => {
    const functions = Array.from({ length: 8 }, (_, index) =>
      crowded('src/zz.ts', 14, {
        name: `f${String(index)}`,
        startLine: index * 20,
        endLine: index * 20 + 19,
      }),
    ).flat();
    const shown = places(crowded('src/large.ts', 40)).filter((line) => line.includes(filler));

    const cut = places([
      ...crowded('src/large.ts', shown.length + 1),
      ...crowded('src/small.ts', 9),
    ]);

    expect(cut.filter((line) => line.endsWith(' here'))).toEqual(['      … 1 more finding here']);
    expect(places(functions).at(-1)).toBe(
      '    src/zz.ts: 98 in f1 (lines 20-39), f2 (lines 40-59), f3 (lines 60-79), f4 (lines 80-99) and 3 more',
    );
  });

  it('counts the files and functions past the first ones', () => {
    const many = Array.from({ length: 30 }, (_, index) =>
      crowded(`src/${String(index).padStart(2, '0')}.ts`, 3),
    ).flat();
    const functions = Array.from({ length: 6 }, (_, index) =>
      crowded('src/zz.ts', 7, {
        name: `f${String(index)}`,
        startLine: index * 10,
        endLine: index * 10 + 9,
      }),
    ).flat();

    expect(places(many).at(-1)).toMatch(/^ {4}… and \d+ more files \(\d+\)$/u);
    expect(places(functions).at(-1)).toMatch(/^ {4}src\/zz\.ts: \d+ in f\d \(.*\)$/u);
  });

  it('prints everything when the findings were filtered', () => {
    const lines = places(crowded('src/large.ts', 40), 'whole');

    expect(lines.filter((line) => line.includes(filler))).toHaveLength(40);
    expect(lines.filter((line) => line.startsWith('  Not shown'))).toEqual([]);
  });
});
