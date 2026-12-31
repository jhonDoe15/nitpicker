import { describe, expect, it } from 'vitest';
import { failureMessagesFor } from '../../failure-messages/test-support/harness.mts';
import { resolveLayout } from '../../layout.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import type { Environments } from '../typed/environment-types.mts';
import { policyPart } from '../../test-support/policy-part.mts';
import { DEFAULT_ENVIRONMENT, TEST_ENVIRONMENTS_VARIABLE } from '../files/environments.mts';
import { domTestedProductionFiles } from './dom-code.mts';
import { hasDomDirective, hasDomDirectiveTests, projectText } from './directives/dom-tests.mts';

const layout = resolveLayout({ sourceRoots: ['src'], testRoots: ['tests'] }, [], {
  javascript: true,
});
const jsdom: Environments = { environment: 'jsdom', scopes: [] };
const RENDER = "export function render() { document.title = 'a'; }\n";
const SERVER = 'export function serve() { return document.title; }\n';
const DOM_TEST = "import { render } from '../src/ui/render.js';\nit('a', () => render());\n";

const { projectWith } = useTemporaryProjects('nitpicker-dom-code-', { keepForFile: true });

const browserProject = {
  'src/ui/render.js':
    "import { label } from './label.js';\nexport function render() { label(); }\n",
  'src/ui/label.js': RENDER.replace('render', 'label'),
  'src/server/serve.js': SERVER,
  'tests/render.test.js': DOM_TEST,
};

async function domPolicy(files: Readonly<Record<string, string>>, environments: Environments) {
  return policyPart(['browser-globals'], {
    files,
    policy: { preset: 'javascript', layout: { sourceRoots: ['src'], testRoots: ['tests'] } },
    variables: { [TEST_ENVIRONMENTS_VARIABLE]: JSON.stringify(environments) },
  });
}

function messagesUnder(
  policy: Awaited<ReturnType<typeof domPolicy>>,
  filename: string,
  code: string,
): string[] {
  const config = [{ rules: { 'no-undef': 'error' } }, ...policy];
  return failureMessagesFor({ config, filename, code });
}

function directive(runner: string, environment: string): string {
  return `/** @${runner}-environment ${environment} */\n`;
}

describe('the browser globals of production code in a DOM-tested project', () => {
  it('covers the production files the DOM tests import, directly or through other files', () => {
    expect(domTestedProductionFiles(layout, jsdom, projectWith(browserProject))).toEqual([
      'src/ui/render.js',
      'src/ui/label.js',
    ]);
  });

  it('lets that code use the browser globals and still flags them in Node-only code', async () => {
    const policy = await domPolicy(browserProject, jsdom);

    expect(messagesUnder(policy, 'src/ui/label.js', RENDER)).toEqual([]);
    expect(messagesUnder(policy, 'src/server/serve.js', SERVER)).toEqual([
      "'document' is not defined.",
    ]);
  });

  it('follows only the tests a DOM scope or a DOM directive puts in the DOM', () => {
    const scoped = {
      environment: DEFAULT_ENVIRONMENT,
      scopes: [{ files: ['tests/ui/**/*.test.js'], ignores: [], environment: 'happy-dom' }],
    };
    const files = {
      'src/ui/render.js': RENDER,
      'src/server/serve.js': SERVER,
      'src/cli/run.js': SERVER,
      'tests/ui/render.test.js': DOM_TEST.replace('../src', '../../src'),
      'tests/serve.test.js': "import '../src/server/serve.js';\nit('a', () => {});\n",
      'tests/run.test.js': `${directive('jest', 'jsdom')}import '../src/cli/run.js';\n`,
    };

    expect(domTestedProductionFiles(layout, scoped, projectWith(files))).toEqual([
      'src/cli/run.js',
      'src/ui/render.js',
    ]);
  });

  it('gives no production code the browser globals when no test runs in a DOM', async () => {
    const policy = await domPolicy(browserProject, {
      environment: DEFAULT_ENVIRONMENT,
      scopes: [],
    });

    expect(policy).toHaveLength(1);
    expect(messagesUnder(policy, 'src/ui/label.js', RENDER)).toEqual([
      "'document' is not defined.",
    ]);
  });

  it('restricts the confusing browser globals outside domain/', async () => {
    const files = {
      ...browserProject,
      'src/main/features/a/domain/b.js': 'export const value = 1;\n',
      'tests/b.test.js': "import '../src/main/features/a/domain/b.js';\n",
    };
    const policy = await domPolicy(files, jsdom);

    expect(messagesUnder(policy, 'src/ui/label.js', 'export const value = name;')).toEqual([
      "Unexpected use of 'name'. `name` here is the browser global, not a local value. Write `window.name` when you mean the global; otherwise take the value as a parameter (`onClick={(event) => ...}`) or declare it.",
    ]);
    const domain = 'src/main/features/a/domain/b.js';
    expect(messagesUnder(policy, domain, 'export const value = name;')).toEqual([]);
  });
});

describe('DOM environment directives in test files', () => {
  it('finds a test file that asks for a DOM environment in its docblock', () => {
    expect(
      hasDomDirectiveTests(
        layout,
        projectWith({ 'tests/a.test.js': directive('vitest', 'happy-dom') }),
      ),
    ).toBe(true);
    expect(
      hasDomDirectiveTests(layout, projectWith({ 'tests/a.test.js': "it('a', () => {});\n" })),
    ).toBe(false);
  });

  it('reads the first environment directive in the file, as Vitest does', () => {
    const later = directive('vitest', 'jsdom').replace('/** ', '').replace(' */\n', '');
    const nodeFirst = `${directive('vitest', DEFAULT_ENVIRONMENT)}const text = '${later}';\n`;

    expect(hasDomDirectiveTests(layout, projectWith({ 'tests/a.test.js': nodeFirst }))).toBe(false);
  });

  it('reads no text from a file outside the project', () => {
    const root = projectWith({ 'tests/a.test.js': directive('vitest', 'jsdom') });

    expect(projectText(root, '../outside.js')).toBe('');
    expect(hasDomDirective(root, '../outside.js')).toBe(false);
    expect(hasDomDirective(root, 'tests/a.test.js')).toBe(true);
  });

  it.each(['@happy-dom/jest-environment', '<rootDir>/env/jsdom.js', './jsdom-env.js'])(
    'finds a DOM environment named by the package or path %s',
    (environment) => {
      const root = projectWith({ 'tests/a.test.js': directive('jest', environment) });

      expect(hasDomDirectiveTests(layout, root)).toBe(true);
    },
  );
});
