import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { createProject } from '../../../testing-rules/test-support/environment-project.mts';
import { scanDomEvidence } from './dom-evidence.mts';
import { closureUsesDom } from './module-closure.mts';
import { projectSetupUsesDom } from './no-unused-dom-environment.mts';

const NOTHING = { touchesDom: false, opaque: false, specifiers: [] };
const DOM = { ...NOTHING, touchesDom: true };
const OPAQUE = { ...NOTHING, opaque: true };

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

  it.each([
    ["vi.stubGlobal('window', {});"],
    ["mocks['stubGlobal']('fetch', {}); vi['stubGlobal']('document', {});"],
    ["stubGlobal('document', {});"],
    ["(() => vi)().stubGlobal('window', {});"],
    ["import { vi as mocks } from 'vitest'; mocks.stubGlobal('window', 1);"],
    ["const mocks = (vi as Vi); mocks.stubGlobal('window', 1);"],
    ["tools.vi.stubGlobal('navigator', 1);"],
    ["vi.spyOn(globalThis, 'document', 'get');"],
    ["Object.defineProperty(globalThis, 'document', {});"],
    ["Reflect.set(<any>globalThis, 'window', {});"],
    ['Object.assign(globalThis!, { document: {} });'],
    ["Object.assign(globalThis, { 'window': {}, [key]: 1 });"],
    ['const { document: page } = globalThis;'],
    ["globalThis['document'];"],
    ['navigator.clipboard;'],
    ['read(navigator);'],
    ['class A extends HTMLElement {}'],
  ])('finds DOM use in %s', (code) => {
    expect(scanned(code)).toMatchObject({ touchesDom: true });
  });

  it.each([
    ["vi.stubGlobal('fetch', {});"],
    ["other.stubGlobal('window', {});"],
    ["vi.spyOn(api, 'window');"],
    ["make()(globalThis, 'window');"],
    ['assign(globalThis, { window: 1 });'],
    ['Object.assign(globalThis, { fetch: {} });'],
    ['const { fetch } = globalThis;'],
    ['const { window: w } = page;'],
    ['let { window: w };'],
    ['let mocks;'],
    ['navigator.language;'],
    ['page[name];'],
    ['type A = Window; interface B { a: Document }'],
    ['class A implements Element {}'],
    ['const make = (document: Page) => document.title;'],
  ])('finds none and hides none in %s', (code) => {
    expect(scanned(code)).toEqual(NOTHING);
  });

  it.each([
    ['vi.stubGlobal(name, {});'],
    ['Object.assign(globalThis, { ...polyfills });'],
    ['import(name);'],
    ['require(name);'],
  ])('cannot tell what %s loads or replaces', (code) => {
    expect(scanned(code)).toEqual(OPAQUE);
  });

  it.each([
    ["import './setup';", ['./setup']],
    ["import type { A } from './a';", []],
    ["import { type A } from './a';", []],
    ["import {} from './a';", ['./a']],
    ["import a, { type B } from './a';", ['./a']],
    ["import * as a from './a';", ['./a']],
    ["import * as a from '@storybook/react';", ['@storybook/react']],
    ["import { Meta } from '@storybook/react';", ['@storybook/react']],
    ["export * from './a';", ['./a']],
    ["export type * from './a';", []],
    ['export {};', []],
    ["import a = require('./a');", ['./a']],
    ["await import('./a');", ['./a']],
    ["require('./a'); require(); load('./b');", ['./a']],
    ["vi.importActual('./a'); vi.fn('./b'); tools.importActual('./c');", ['./a']],
    ["mock.module('./a'); t.mock.module('./b'); t.other.module('./c');", ['./a', './b']],
    ["a().module('./c'); other.module('./d');", []],
  ])('lists the modules %s loads', (code, specifiers) => {
    expect(scanned(code)).toEqual({ ...NOTHING, specifiers });
  });

  it('finds DOM use in an import of a DOM package or a component file', () => {
    expect(scanned("import '@testing-library/react';")).toMatchObject({ touchesDom: true });
    expect(scanned("import './view.vue';")).toMatchObject({ touchesDom: true });
    expect(scanned("import { composeStory as c } from '@storybook/react';")).toEqual({
      ...DOM,
      specifiers: ['@storybook/react'],
    });
  });

  it('asks no setup files where the options name none', () => {
    expect(projectSetupUsesDom({ environment: 'jsdom' }, root, [])).toBe(false);
    expect(projectSetupUsesDom(undefined, root, [])).toBe(false);
  });

  it('reads JSX in a component and in a plain JavaScript helper', () => {
    const code = 'export const view = <main title={document.title} />;';
    expect(scanned(code, 'view.js')).toEqual(DOM);
    expect(scanned(code, 'view.tsx')).toEqual(DOM);
  });

  it('follows no DOM through stylesheets and declaration files', () => {
    const entry = path.join(root, 'entry.ts');
    expect(closureUsesDom(entry, ['./theme.css', './env.d.ts'])).toBe(false);
  });
});
