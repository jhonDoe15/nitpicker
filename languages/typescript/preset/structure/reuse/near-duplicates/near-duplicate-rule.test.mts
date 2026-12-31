import { describe, expect, it } from 'vitest';
import type { PolicyInput } from '../../test-support/policy-views.mts';
import {
  type ProjectFiles,
  bothSides,
  exceptionFor,
  findingsOf,
  newFindings,
  rows,
  source,
} from '../../test-support/reuse-project.mts';

const RULE = 'near-duplicate';
const TOP = 'src/toolbar/align-top.ts';
const BOTTOM = 'src/toolbar/align-bottom.ts';
const GENERIC =
  'Extract one function for both types, generic or over a shared trait or supertype, and call it from both places. Pass in what it cannot get from the type, such as a constructor.';
const PARAMETER =
  'Extract one function that takes the differing values as parameters, and call it from both places.';
const RENDER = "import { render, type Element } from '../render';";

function align(name: string, side: string, renderImport = RENDER) {
  return source(
    renderImport,
    '',
    `export function ${name}(elements: Element[], translate: (key: string) => string) {`,
    '  const selected = elements.filter((element) => !element.locked && element.visible);',
    `  const label = translate('labels.${side}');`,
    `  return render(selected, { label, shortcut: 'Shift+${side}', group: 'align' });`,
    '}',
  );
}

const COPIES = {
  [TOP]: align('alignTop', 'top'),
  [BOTTOM]: align('alignBottom', 'bottom'),
  'src/render.ts': source(
    'export type Element = { locked: boolean; visible: boolean };',
    'export function render(elements: Element[], options: object) {',
    '  return [elements, options];',
    '}',
  ),
};

function nearDuplicates(files: ProjectFiles, policy?: PolicyInput) {
  return findingsOf(files, policy).filter(({ rule }) => rule === RULE);
}

describe('near-duplicate in TypeScript and JavaScript', () => {
  it('reports a copied function that differs in literals once, at the copy that sorts last', () => {
    const findings = nearDuplicates(COPIES);

    expect(rows(findings)).toEqual([[RULE, TOP, `${RULE}:${BOTTOM}#alignBottom|${TOP}#alignTop`]]);
    expect(findings[0]?.message).toBe(
      [
        `alignTop is a copy of alignBottom (${BOTTOM}:3) apart from 2 values`,
        '("labels.top" / "labels.bottom" and "Shift+top" / "Shift+bottom").',
        'Extract one function that takes the differing values as parameters, and call it from',
        `both places. If this is intended, add ${exceptionFor(RULE, TOP)}`,
        'to "exceptions" in nitpicker.config.json.',
      ].join(' '),
    );
    expect(findings[0]?.location).toEqual({ line: 3 });
  });

  it('counts a call to a function imported from another module as a difference', () => {
    const otherRender = "import { render, type Element } from '../draw';";
    const files = {
      ...COPIES,
      [BOTTOM]: align('alignBottom', 'top', otherRender),
      'src/draw.ts': COPIES['src/render.ts'],
    };

    expect(nearDuplicates(files)[0]?.message).toBe(
      [
        `alignTop is a copy of alignBottom (${BOTTOM}:3) apart from 1 value`,
        '(render.ts#render / draw.ts#render). Extract one function that takes the differing values',
        `as parameters, and call it from both places. If this is intended, add ${exceptionFor(RULE, TOP)}`,
        'to "exceptions" in nitpicker.config.json.',
      ].join(' '),
    );
  });

  it.each([
    ['an annotation', 'const found: NAME[] = [];', '1 type (Alpha[] / Beta[])', GENERIC],
    ['a class it creates', 'const found = [new NAME()];', '1 value (Alpha / Beta)', PARAMETER],
    ['both', 'const found = new NAME(); let last: NAME;', '1 type (Alpha / Beta)', GENERIC],
  ])('fits its advice to copies that differ in %s', (_, declaration, difference, advice) => {
    const load = (name: string) =>
      source(
        `export function load${name}(rows: Rows, log: Log) {`,
        `  ${declaration.replaceAll('NAME', name)}`,
        '  for (const row of rows.visible(log)) {',
        '    log.write(row.id, row.owner, found);',
        '  }',
        '  return log.close(found, rows.size);',
        '}',
      );
    const found = nearDuplicates({ 'src/z.ts': load('Alpha'), 'src/a.ts': load('Beta') });

    expect(found.map(({ message }) => message)).toEqual([
      [
        `loadAlpha is a copy of loadBeta (src/a.ts:1) apart from ${difference}. ${advice}`,
        `If this is intended, add ${exceptionFor(RULE, 'src/z.ts')} to "exceptions" in nitpicker.config.json.`,
      ].join(' '),
    ]);
  });

  it('reports a copy only once it is new, not one the base already had', () => {
    const base = { 'src/render.ts': COPIES['src/render.ts'], [BOTTOM]: COPIES[BOTTOM] };

    expect(rows(newFindings(bothSides(base, COPIES))).filter(([rule]) => rule === RULE)).toEqual([
      [RULE, TOP, `${RULE}:${BOTTOM}#alignBottom|${TOP}#alignTop`],
    ]);
    expect(newFindings(bothSides(COPIES, COPIES))).toEqual([]);
  });

  it('leaves out test files and excepted copies', () => {
    const tests = { ...COPIES, [TOP]: undefined, 'src/toolbar/align-top.test.ts': COPIES[TOP] };
    const exceptions = [{ rule: RULE, paths: [TOP], reason: 'toolbar actions stay apart' }];

    expect(
      nearDuplicates(
        Object.fromEntries(
          Object.entries(tests).flatMap(([file, text]) =>
            text === undefined ? [] : [[file, text]],
          ),
        ),
      ),
    ).toEqual([]);
    expect(nearDuplicates(COPIES, { exceptions })).toEqual([]);
  });

  it('reads JavaScript files the same way', () => {
    const javascript = Object.fromEntries(
      Object.entries(COPIES).map(([file, text]) => [
        file.replace(/\.ts$/u, '.js'),
        text
          .replace(', type Element', '')
          .replaceAll(/: Element\[\]|: \(key: string\) => string|: object/gu, '')
          .replace(/^export type .*\n/mu, ''),
      ]),
    );

    expect(rows(nearDuplicates(javascript))).toEqual([
      [
        RULE,
        'src/toolbar/align-top.js',
        `${RULE}:src/toolbar/align-bottom.js#alignBottom|src/toolbar/align-top.js#alignTop`,
      ],
    ]);
  });

  it('still inlines a small helper that no other function is compared with', () => {
    const load = (name: string, pushed: string) =>
      source(
        `export function ${name}(rows: Row[], limit: number) {`,
        '  const out: string[] = [];',
        '  for (const row of rows) {',
        '    if (row.size > limit && row.active) {',
        `      out.push(${pushed});`,
        '    }',
        '  }',
        '  audit(out.length, limit);',
        '  return out.sort();',
        '}',
      );
    const label =
      "function label(row: Row) { return row.name.trim().toUpperCase() + ':' + row.id; }";
    const files = {
      'src/users.ts': source(label, load('loadUsers', 'label(row)')),
      'src/groups.ts': load('loadGroups', "row.name.trim().toUpperCase() + ':' + row.id"),
    };

    expect(nearDuplicates(files)[0]?.message).toContain('once same-file helper calls are inlined');
  });
});
