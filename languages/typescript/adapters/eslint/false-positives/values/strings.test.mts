import { describe, expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

describe('no-template-curly-in-string with template-language text', () => {
  const RULE = 'no-template-curly-in-string';

  it('drops strings whose placeholders all use double braces', () => {
    const source = `const step = "\${{ secrets.TOKEN }}";
const view = '\${{ values.name }} and \${{ values.owner }}';
`;
    const reports = [{ needle: '"${{ secrets.TOKEN }}"' }, { needle: "'${{ values.name }}" }];
    expect(keptNeedles('src/workflow.ts', source, RULE, reports)).toStrictEqual([]);
  });

  it('keeps single-brace placeholders, also next to double braces', () => {
    const source = `const message = 'Hello \${name}';
const mixed = '\${{ values.name }} \${owner}';
`;
    const reports = [{ needle: "'Hello ${name}'" }, { needle: "'${{ values.name }} ${owner}'" }];
    expect(keptNeedles('src/workflow.ts', source, RULE, reports)).toHaveLength(2);
  });

  it('keeps reports that are not on a string, and escaped template text', () => {
    const source = 'const template = `\\${{ values.name }}`;\nconst other = 1;\n';
    const reports = [{ needle: 'other' }, { needle: '`\\${{ values.name }}`' }];
    expect(keptNeedles('src/workflow.ts', source, RULE, reports)).toStrictEqual(['other']);
  });
});
