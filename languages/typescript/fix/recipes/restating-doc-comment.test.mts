import { describe, expect, it } from 'vitest';
import { typescriptRestatingDocCommentRecipe } from './restating-doc-comment.mts';

type Edit = { readonly start: number; readonly end: number; readonly text: string };
type PlannedFix = { readonly edits: readonly Edit[]; readonly finding: { readonly line: number } };

type PlanInput = {
  readonly files: readonly { readonly path: string; readonly text: string }[];
  readonly inputs: Readonly<Record<string, unknown>>;
};

function plan(input: PlanInput): { readonly fixes: readonly PlannedFix[] } {
  return typescriptRestatingDocCommentRecipe.plan(input);
}

function apply(name: string, text: string, inputs: Readonly<Record<string, unknown>> = {}) {
  const { fixes } = plan({ files: [{ path: name, text }], inputs });
  const edits = fixes
    .flatMap((fix) => fix.edits)
    .toSorted((left, right) => right.start - left.start);
  return {
    fixes,
    text: edits.reduce(
      (result, edit) => result.slice(0, edit.start) + edit.text + result.slice(edit.end),
      text,
    ),
  };
}

const SOURCE = `/** Gets the user name. */
export function getUserName() {
  return 'a';
}

/**
 * Seconds before the session expires, counted from the last request.
 */
export const sessionTimeout = 60;

/**
 * User account.
 */
export type UserAccount = {
  /** The id. */
  id: string;
  /** Email address, lower case. */
  email: string;
};

/** Helper. */
function helper() {}
`;

describe('typescriptRestatingDocCommentRecipe', () => {
  it('is a safe recipe for the typescript preset and the no-comments rule', () => {
    expect([
      typescriptRestatingDocCommentRecipe.presets,
      typescriptRestatingDocCommentRecipe.safety,
      typescriptRestatingDocCommentRecipe.scope,
      typescriptRestatingDocCommentRecipe.rules,
    ]).toEqual([
      ['typescript'],
      'safe',
      'file',
      [{ tool: 'eslint', rule: 'nitpicker/no-comments' }],
    ]);
  });

  it('deletes the exported doc comments that only restate the name, members included', () => {
    const { fixes, text } = apply('src/a.ts', SOURCE);

    expect(text).toBe(`export function getUserName() {
  return 'a';
}

/**
 * Seconds before the session expires, counted from the last request.
 */
export const sessionTimeout = 60;

export type UserAccount = {
  id: string;
  /** Email address, lower case. */
  email: string;
};

/** Helper. */
function helper() {}
`);
    expect(fixes.map(({ finding }) => finding.line)).toEqual([1, 11, 15]);
  });

  it('reads TSX, and leaves a doc comment that shares its line with code', () => {
    const tsx = '/** Button. */\nexport const Button = () => <b />;\n';
    const inline = 'export const a = 1; /** A. */\nexport const b = 2;\n';

    expect(apply('src/Button.tsx', tsx).text).toBe('export const Button = () => <b />;\n');
    expect(apply('src/b.ts', inline).fixes).toEqual([]);
  });

  it.each([
    ['export const userName = 1;', 1],
    ['export const userName = 1, other = 2;', 0],
    ['export const { userName } = names;', 0],
    ['export default function userName() {}', 1],
    ['export default function () {}', 0],
    ['export default class UserName {}', 1],
    ['export default 5;', 0],
    ["export * from './user-name';", 0],
    ['export { userName };', 0],
    ['function userName() {}', 0],
    ['interface A { userName: string }', 0],
    [');', 0],
    ['', 0],
  ])('judges the comment before %s', (code, count) => {
    const text =
      code === ');' ? 'use(\n/** The user name. */\n);' : `/** The user name. */\n${code}`;

    expect(apply('src/a.ts', text).fixes).toHaveLength(count);
  });

  it.each([
    ["'userName': string", 1],
    ['userName(): string', 1],
    ['5: string', 0],
    ['[userName: string]: string', 0],
  ])('judges the comment before the type member %s', (member, count) => {
    const type = `{\n/** The user name. */\n${member} }`;

    expect(apply('src/a.ts', `export type A = ${type};`).fixes).toHaveLength(count);
    expect(apply('src/a.ts', `type A = ${type};`).fixes).toEqual([]);
    expect(apply('src/a.ts', `export type A = B<${type}>;`).fixes).toEqual([]);
    expect(apply('src/a.ts', `export interface A ${type}`).fixes).toEqual([]);
  });

  it('skips JavaScript files, files it cannot parse and files an exception covers', () => {
    expect(apply('src/a.js', SOURCE).fixes).toEqual([]);
    expect(apply('src/a.ts', 'export const = ;').fixes).toEqual([]);
    expect(apply('src/a.ts', SOURCE, { isExcepted: () => true }).fixes).toEqual([]);
  });
});
