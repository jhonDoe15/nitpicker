import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { withEngineNoticesSync } from '../../../../shared/engine/notices/notice-scope.mts';
import { headPolicyEnvironment, withHeadPolicyFile } from '../head-policy.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';
import { structureFindings } from './structure-findings.mts';
import { typedFindings } from './test-support/typed-findings.mts';

const RULES = ['class-methods-limit', 'mutable-state-escape', 'unused-option'];
const { projectWith } = useTemporaryProjects('nitpicker-typed-checks-');

const METHODS = Array.from({ length: 21 }, (_, index) => `  m${String(index)}() {}`);
const FILES = {
  'package.json': '{ "name": "app", "private": true }',
  'tsconfig.json': '{ "compilerOptions": { "strict": true }, "include": ["src"] }',
  'src/cart.ts':
    'export class Cart {\n  private items: string[] = [];\n  list() { return this.items; }\n}\n',
  'src/large.ts': ['export class Large {', ...METHODS, '}', ''].join('\n'),
  'src/title.ts': [
    'export function title(text: string, options: { upper?: boolean } = {}): string {',
    '  return options.upper ? text.toUpperCase() : text;',
    '}',
    '',
  ].join('\n'),
  'src/use.ts': [
    "import { Cart } from './cart';",
    "import { title } from './title';",
    "export function fill(cart: Cart) { cart.list().push(title('x')); }",
    '',
  ].join('\n'),
};

function toolErrors(problem: string) {
  return ['unused-api', 'design-signals'].map((rule) => ({
    tool: 'structure',
    rule,
    path: '.',
    identity: rule,
    message: `${rule} could not run: ${problem}`,
    classification: 'tool-error',
  }));
}

describe('the structure rules that need types', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('report beside the other structure rules', () => {
    expect(
      typedFindings(projectWith(FILES), RULES)
        .map(({ rule }) => rule)
        .toSorted(),
    ).toEqual(RULES);
  });

  it('are named in a note when they are off, and the other rules still report', () => {
    vi.stubEnv('NITPICKER_TYPED_ENGINE', 'off');
    const root = projectWith(FILES);
    const { value, runNotes, failures } = withEngineNoticesSync(() => typedFindings(root, RULES));

    expect(value.map(({ rule }) => rule)).toEqual(['class-methods-limit']);
    expect(failures).toEqual([]);
    expect(runNotes.map(({ message }) => message.split(' did not run')[0])).toEqual([
      'The typed fact checks (unused API, design signals, public contract use)',
    ]);
  });

  it('fail one by one without a compiler, and the other rules still report', () => {
    const projectRoot = projectWith(FILES);
    const typed = {
      unavailable: 'no TypeScript 7 compiler',
      config: path.join(projectRoot, 'tsconfig.json'),
    };
    const findings = withHeadPolicyFile({ metrics: false }, (policyFile) =>
      structureFindings(
        { projectRoot, analyzerName: 'structure', typed },
        { ...process.env, ...headPolicyEnvironment(policyFile) },
      ),
    );

    expect(findings.map(({ rule }) => rule)).toEqual([
      'class-methods-limit',
      'unused-api',
      'design-signals',
    ]);
    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual(
      toolErrors('no TypeScript 7 compiler'),
    );
  });

  it('name the option of a config that the compiler does not know', () => {
    const root = projectWith({
      ...FILES,
      'tsconfig.json': '{ "compilerOptions": { "strickt": true } }',
    });
    const errors = typedFindings(root, []);

    expect(errors.map(({ rule }) => rule)).toEqual(['unused-api', 'design-signals']);
    expect(errors[0]?.message).toMatch(
      /^unused-api could not run: .*Unknown compiler option 'strickt'\. Did you mean 'strict'\?.*$/su,
    );
  });
});
