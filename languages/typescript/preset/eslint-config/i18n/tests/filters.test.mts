import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { type ReportFilter, withReportFilter } from '../../typed/rule-views.mts';
import {
  dropCodeSamples,
  dropTagIgnoringCalls,
  dropTextWithoutLetters,
  reportOncePerNode,
} from '../i18n-filters.mts';

type Target = { readonly filter: ReportFilter; readonly selector: string };

function kept(code: string, { filter, selector }: Target, at: 'node' | 'file' = 'node'): number {
  const rule: Rule.RuleModule = {
    meta: { type: 'problem', schema: [], messages: { seen: 'Seen.' } },
    create: (context) => ({
      [selector](node: Rule.Node) {
        context.report(
          at === 'node'
            ? { node, messageId: 'seen' }
            : { loc: { line: 1, column: 0 }, messageId: 'seen' },
        );
      },
    }),
  };
  return new Linter().verify(code, [
    {
      files: ['**/*.js'],
      languageOptions: { parserOptions: { ecmaFeatures: { jsx: true } } },
      plugins: { demo: { rules: { report: withReportFilter(rule, filter) } } },
      rules: { 'demo/report': 'error' },
    },
  ]).length;
}

const text = (selector: string): Target => ({ filter: dropTextWithoutLetters, selector });

describe('dropping text without letters', () => {
  it.each([
    ["'&nbsp;&AMP;';", 0],
    ["'&bogus;';", 1],
    ["'&constructor;';", 1],
    ["'&#65;';", 1],
    ["'&#x41;';", 1],
    ["'&#9;&#x9;';", 0],
    ["'&#x110000;';", 1],
  ])('decodes the entities of %s', (code, count) => {
    expect(kept(code, text('Literal'))).toBe(count);
  });

  it.each([
    ['<a title="Save" />;', 'JSXAttribute', 1],
    ['<a hidden />;', 'JSXAttribute', 0],
    ['`Save ${x}`;', 'TemplateLiteral', 1],
    ['`${x}: `;', 'TemplateLiteral', 0],
    ['label;', 'Identifier', 1],
    ['12;', 'Literal', 0],
  ])('reads the text of %s', (code, selector, count) => {
    expect(kept(code, text(selector))).toBe(count);
  });

  it('drops a report that names no node', () => {
    expect(kept("'Save';", text('Literal'), 'file')).toBe(0);
  });
});

describe('the other message filters', () => {
  it('keeps a report that names no node when looking for code samples', () => {
    const target = { filter: dropCodeSamples, selector: 'Literal' };

    expect(kept("<code>{'Save'}</code>;", target, 'file')).toBe(1);
  });

  it.each([
    ['f(a, b);', 1],
    ['f(a, b, { ignoreTag: true });', 0],
    ["f(a, b, { 'ignoreTag': true });", 0],
    ['f(a, b, { [x + y]: true });', 1],
  ])('ignores tags only where the call asks for it: %s', (code, count) => {
    expect(kept(code, { filter: dropTagIgnoringCalls, selector: 'CallExpression' })).toBe(count);
  });

  it('keeps a report on a JSX element, which passes no call options', () => {
    const target = { filter: dropTagIgnoringCalls, selector: 'JSXOpeningElement' };

    expect(kept('<a />;', target)).toBe(1);
  });

  it('reports one place once when the report names no node', () => {
    const filter = reportOncePerNode();
    const at = (line: number) => ({ loc: { line, column: 0 }, messageId: 'seen' });

    expect([at(1), at(1), at(2)].map(filter)).toEqual([at(1), undefined, at(2)]);
  });
});
