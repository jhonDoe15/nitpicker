import { describe, expect, it } from 'vitest';
import { bareReport } from '../../test-support/bare-report.mts';
import { renderConsoleSummary } from '../../summary.mts';

function finding(path: string, message: string) {
  return { tool: 'lint', rule: 'r', path, message, classification: 'enforceable' };
}

function route(paths: readonly string[]): string {
  const entry = JSON.stringify({ rule: 'r', paths, reason: '...' });
  return `If this is intended, add ${entry} to "exceptions" in nitpicker.config.json.`;
}

function groupOf(messages: readonly string[]): string[] {
  const newFindings = messages.map((message, index) => finding(`src/${String(index)}.ts`, message));
  const lines = renderConsoleSummary(bareReport({ newFindings }), {
    color: false,
    details: false,
  }).split('\n');
  return lines.slice(3, -2);
}

describe('the exception route of a rule group', () => {
  it('keeps a route whose entry is not JSON with each message', () => {
    const broken = 'If this is intended, add {oops} to "exceptions" in nitpicker.config.json.';

    expect(groupOf([`One. ${broken}`, `Two. ${broken}`])).toEqual([
      `  lint/r: ${broken}`,
      '    src/0.ts One.',
      '    src/1.ts Two.',
    ]);
  });

  it.each([
    ['several paths', ['src/0.ts', 'src/1.ts']],
    ['another path', ['lib/**']],
  ])('gives no folder suffix for an entry that names %s', (_name, paths) => {
    expect(groupOf([`Bad. ${route(paths)}`, `Bad. ${route(['src/1.ts'])}`])).toEqual([
      '  lint/r: Bad.',
      '    src/0.ts',
      '    src/1.ts',
      `    ${route(['<path>'])}`,
    ]);
  });

  it('does not end a sentence at an abbreviation', () => {
    expect(groupOf(['Use one e.g. A. Then stop.', 'Use one e.g. B. Then stop.'])).toEqual([
      '  lint/r: Then stop.',
      '    src/0.ts Use one e.g. A.',
      '    src/1.ts Use one e.g. B.',
    ]);
  });
});
