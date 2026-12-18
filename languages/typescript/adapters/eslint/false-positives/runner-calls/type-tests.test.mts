import { describe, expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

const RULE = '@typescript-eslint/ban-ts-comment';
const TEXT = 'Do not use "@ts-expect-error" because it alters compilation errors.';

const TYPE_TEST = `import { Select } from './Select';

// @ts-expect-error: value must be a string
<Select value={1} />;

// @ts-expect-error
<Select value={2} />;
`;

describe('ban-ts-comment in type test files', () => {
  it('drops a described @ts-expect-error in a test file without runtime tests', () => {
    const reports = [{ needle: '// @ts-expect-error: value', text: TEXT }];
    expect(keptNeedles('src/Select.spec.tsx', TYPE_TEST, RULE, reports)).toStrictEqual([]);
    expect(keptNeedles('src/Select.test-d.tsx', TYPE_TEST, RULE, reports)).toStrictEqual([]);
  });

  it('drops a described block comment directive in a file calling only helpers', () => {
    const source = `build()();
/* @ts-expect-error: value must be a string */
<Select value={1} />;
`;
    const reports = [{ needle: '/* @ts-expect-error: value must be a string */', text: TEXT }];
    expect(keptNeedles('src/Select.spec.tsx', source, RULE, reports)).toStrictEqual([]);
  });

  it('keeps an undescribed directive, runtime test files and source files', () => {
    const undescribed = [{ needle: '// @ts-expect-error\n', text: TEXT }];
    expect(keptNeedles('src/Select.spec.tsx', TYPE_TEST, RULE, undescribed)).toHaveLength(1);
    const described = [{ needle: '// @ts-expect-error: value', text: TEXT }];
    expect(keptNeedles('src/Select.tsx', TYPE_TEST, RULE, described)).toHaveLength(1);
    const runtime = `${TYPE_TEST}it('renders', () => {});\n`;
    expect(keptNeedles('src/Select.spec.tsx', runtime, RULE, described)).toHaveLength(1);
  });

  it('keeps @ts-ignore reports in type test files', () => {
    const source = '// @ts-ignore: value must be a string\nconst value: string = 1;\n';
    const reports = [
      { needle: '// @ts-ignore', text: 'Use "@ts-expect-error" instead of "@ts-ignore".' },
    ];
    expect(keptNeedles('src/value.test-d.ts', source, RULE, reports)).toHaveLength(1);
  });
});
