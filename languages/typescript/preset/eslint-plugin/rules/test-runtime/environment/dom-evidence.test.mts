import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { createProject } from '../../../testing-rules/test-support/environment-project.mts';
import { scanDomEvidence } from './dom-evidence.mts';
import { closureUsesDom } from './module-closure.mts';

const root = createProject({
  'theme.css': '.a {}\n',
  'env.d.ts': 'export declare const element: HTMLElement;\n',
});

function scanned(code: string, file = 'helper.ts') {
  const { touchesDom, opaque, specifiers } = scanDomEvidence(code, file);
  return { touchesDom, opaque, specifiers };
}

describe('DOM evidence in a scanned module', () => {
  it.each([
    "import { vi as mocks } from './doubles'; mocks.stubGlobal('window', 1);",
    'vi.stubGlobal();',
    'Object.assign(globalThis);',
    'Object.freeze(globalThis);',
  ])('finds none in %s', (code) => {
    expect(scanDomEvidence(code, 'helper.ts')).toHaveProperty('touchesDom', false);
    expect(scanDomEvidence(code, 'helper.ts')).toHaveProperty('opaque', false);
  });

  it.each(['Object.assign(globalThis, polyfills);', 'const { ...rest } = globalThis;'])(
    'cannot tell which globals %s replaces',
    (code) => {
      expect(scanned(code)).toEqual({ touchesDom: false, opaque: true, specifiers: [] });
    },
  );

  it('counts a DOM global destructured from the global object', () => {
    expect(scanned('const { window } = globalThis;')).toEqual({
      touchesDom: true,
      opaque: false,
      specifiers: [],
    });
  });

  it.each([
    ['import alias = Outer.Inner;', []],
    ["import type view = require('@testing-library/react');", []],
    ["import preview from '@storybook/react';", ['@storybook/react']],
  ])('takes no DOM evidence from %s', (code, specifiers) => {
    expect(scanned(code)).toEqual({ touchesDom: false, opaque: false, specifiers });
  });

  it('reads JSX in a plain JavaScript helper', () => {
    const code = 'export const view = <main title={document.title} />;';
    expect(scanned(code, 'view.js')).toEqual({ touchesDom: true, opaque: false, specifiers: [] });
  });

  it('follows no DOM through stylesheets and declaration files', () => {
    const entry = path.join(root, 'entry.ts');
    expect(closureUsesDom(entry, ['./theme.css', './env.d.ts'])).toBe(false);
  });
});
