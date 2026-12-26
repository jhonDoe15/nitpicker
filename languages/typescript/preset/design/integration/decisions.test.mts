import { beforeAll, describe, expect, it } from 'vitest';
import { validateFacts } from '../../../../../shared/rules/facts/schema.mts';
import { sharedFactFindings } from '../../../../../shared/rules/facts/evaluate.mts';
import {
  type ProjectFacts,
  byId,
  callsOf,
  factsOfFiles,
  factsOfFixture,
} from '../test-support/project.mts';

let facts: ProjectFacts;

beforeAll(() => {
  facts = factsOfFixture('decisions');
});

describe('the decisions of a fixture project', () => {
  it('produces facts that pass the schema', () => {
    expect(() => {
      validateFacts(facts);
    }).not.toThrow();
  });

  it('lists the enum and literal union types with their cases', () => {
    expect(facts.types.filter(({ kind }) => kind === 'enum')).toEqual([
      {
        id: 'src/decisions.ts#Mode',
        file: 'src/decisions.ts',
        name: 'Mode',
        line: 1,
        kind: 'enum',
        exported: true,
        cases: ['fast', 'slow', 'off'],
      },
      {
        id: 'src/decisions.ts#Level',
        file: 'src/decisions.ts',
        name: 'Level',
        line: 3,
        kind: 'enum',
        exported: true,
        cases: ['Low', 'Mid', 'High'],
      },
    ]);
  });

  it.each([
    [
      'src/decisions.ts#Invoice.describe',
      [
        {
          subject: 'src/decisions.ts#Invoice.status',
          groups: [['fast']],
          line: 20,
          otherwise: true,
          selects: true,
        },
      ],
    ],
    [
      'src/decisions.ts#bySwitch',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow'], ['off']],
          line: 30,
          selects: true,
        },
      ],
    ],
    [
      'src/decisions.ts#withDefault',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast']],
          line: 41,
          otherwise: true,
          selects: true,
        },
      ],
    ],
    [
      'src/decisions.ts#chain',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow'], ['off']],
          line: 50,
          otherwise: true,
        },
      ],
    ],
    [
      'src/decisions.ts#includesTuple',
      [{ subject: 'src/decisions.ts#Mode', groups: [['fast', 'slow']], line: 60 }],
    ],
    [
      'src/decisions.ts#ternary',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast'], ['slow']],
          line: 67,
          otherwise: true,
        },
      ],
    ],
    [
      'src/decisions.ts#fieldSwitch',
      [
        {
          subject: 'src/decisions.ts#Order.status',
          groups: [['fast'], ['off']],
          line: 71,
          selects: true,
        },
      ],
    ],
    [
      'src/decisions.ts#enumChain',
      [{ subject: 'src/decisions.ts#Level', groups: [['Low'], ['High']], line: 81 }],
    ],
    [
      'src/decisions.ts#mixedChain',
      [
        { subject: 'src/decisions.ts#Mode', groups: [['fast']], line: 90, otherwise: true },
        { subject: 'src/decisions.ts#Mode', groups: [['slow']], line: 92 },
      ],
    ],
    [
      'src/decisions.ts#answers',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow']],
          line: 146,
          otherwise: true,
        },
      ],
    ],
    [
      'src/decisions.ts#answersOrThrows',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow'], ['off']],
          line: 171,
          otherwise: true,
        },
      ],
    ],
    [
      'src/decisions.ts#answersOrFails',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow']],
          line: 184,
          otherwise: true,
        },
      ],
    ],
    [
      'src/decisions.ts#answersByCall',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow']],
          line: 195,
          otherwise: true,
          selects: true,
        },
      ],
    ],
    [
      'src/decisions.ts#answersPartly',
      [
        {
          subject: 'src/decisions.ts#Mode',
          groups: [['fast', 'slow'], ['off']],
          line: 157,
          selects: true,
        },
      ],
    ],
    ['src/decisions.ts#plainText', undefined],
    ['src/decisions.ts#nonConstant', undefined],
    [
      'src/decisions.ts#optionalMode',
      [{ subject: 'src/decisions.ts#Mode', groups: [['off']], line: 115 }],
    ],
    ['src/decisions.ts#negated', undefined],
    ['src/decisions.ts#plainSwitch', undefined],
    ['src/decisions.ts#readsDecide', undefined],
  ])('lists the decisions of %s', (id, expected) => {
    expect(byId(facts.callables, id).decisions).toEqual(expected);
  });

  it.each([
    [
      'src/decisions.ts#fieldSwitch',
      [{ type: 'src/decisions.ts#Order', fields: ['status'], line: 71, decided: ['status'] }],
    ],
    [
      'src/decisions.ts#readsDecide',
      [
        {
          type: 'src/decisions.ts#Order',
          fields: ['total', 'id', 'level'],
          line: 139,
          decided: ['total', 'id'],
        },
      ],
    ],
  ])('lists the reads of %s with the fields that decide', (id, expected) => {
    expect(byId(facts.callables, id).reads).toEqual(expected);
  });

  it.each([
    ['src/resources.ts#Handle.[Symbol.dispose]', undefined],
    ['src/resources.ts#Handle.write', undefined],
    [
      'src/resources.ts#useHandle',
      [
        { target: 'src/resources.ts#Handle.write', line: 9, receiver: 'handle' },
        {
          target: 'src/resources.ts#Handle.[Symbol.dispose]',
          line: 8,
          receiver: 'handle',
          cleanup: true,
        },
      ],
    ],
  ])(
    'lists the calls of %s, with the disposal of a using declaration as a cleanup',
    (id, expected) => {
      expect(callsOf(facts, id)).toEqual(expected);
    },
  );

  it('reads an enum member of a merged namespace as no constant', () => {
    const merged = factsOfFiles({
      'src/merged.ts': [
        'export enum Level { Low, High }',
        'export namespace Level { export const Extra = 1; }',
        'export function pick(level: number): number {',
        '  if (level === Level.Low) { return 1; } else if (level === Level.Extra) { return 2; }',
        '  return 0;',
        '}',
      ].join('\n'),
    });
    expect(byId(merged.callables, 'src/merged.ts#pick').decisions).toEqual(undefined);
  });
});

describe('the state a condition of a fixture project decides on', () => {
  it('counts properties, inherited ones too, and no method that shares a field name', () => {
    const project = factsOfFiles({
      'src/base.ts': 'export class Base { status = "new"; }',
      'src/job.ts': [
        "import { Base } from './base.ts';",
        'export class Job extends Base {',
        '  tries = 0;',
        '  active(): boolean { return this.tries > 0; }',
        '}',
        'export class Switch { active = false; }',
      ].join('\n'),
      'src/run.ts': [
        "import type { Job } from './job.ts';",
        'export function run(job: Job): number {',
        '  return job.active() && job.status === "new" && job.tries < 3 ? 1 : 0;',
        '}',
      ].join('\n'),
    });
    expect(byId(project.callables, 'src/run.ts#run').reads).toEqual([
      {
        type: 'src/job.ts#Job',
        fields: ['active', 'status', 'tries'],
        line: 3,
        decided: ['status', 'tries'],
      },
    ]);
  });
});

describe('the members of a fixture project that only refuse', () => {
  it('marks a body that only throws that it is not supported', () => {
    const project = factsOfFiles({
      'src/store.ts': [
        'export interface Storage { write(value: string): void; flush(): void; close(): void }',
        'export class Archive implements Storage {',
        "  write(): void { throw new Error('write is not supported'); }",
        "  flush(): void { throw new Error('disk is full'); }",
        '  close(): void {}',
        '}',
        'export class Stream {',
        '  write(): void { throw new NotImplementedError(); }',
        '  flush(name: string): void { throw new Error(`${name}: unsupported`); }',
        '}',
      ].join('\n'),
    });
    expect(
      project.callables.filter((callable) => callable.refuses === true).map(({ id }) => id),
    ).toEqual([
      'src/store.ts#Archive.write',
      'src/store.ts#Stream.write',
      'src/store.ts#Stream.flush',
    ]);
    expect(byId(project.callables, 'src/store.ts#Storage.write').name).toBe('write');
  });
});

describe('refused-member over a TypeScript project', () => {
  it('matches a stub that omits parameters to a member of an extended interface', () => {
    const stub = "write(): void { throw new Error('not supported'); }";
    const project = factsOfFiles({
      'src/store.ts': [
        'export interface Writer { write(value: string): void }',
        'export interface Storage extends Writer { read(): string }',
        `export class Archive implements Storage { read() { return 'a'; } ${stub} }`,
        `export class Snapshot implements Storage { read() { return 's'; } ${stub} }`,
      ].join('\n'),
    });
    const findings = sharedFactFindings(project, {
      language: 'typescript',
      analyzerName: 'structure',
      rules: ['refused-member'],
    });
    expect(findings.map(({ message }) => message)).toEqual([
      '2 implementations of Writer only refuse `write`: Archive.write (src/store.ts:3), ' +
        'Snapshot.write (src/store.ts:4). Writer is wider than what they can do; move `write` to ' +
        'an interface that only the implementations able to answer it declare. If this is ' +
        'intended, add {"rule":"refused-member","paths":["src/store.ts"],"reason":"..."} to ' +
        '"exceptions" in nitpicker.config.json.',
    ]);
  });
});

const PASSES = {
  'src/model.ts': `
export class Index { size = 3; knows(name: string) { return name.length < this.size; } }
export interface Clock { isPast(time: number): boolean }
export class Money {
  constructor(private readonly cents: number) {}
  isZero() { return this.cents === 0; }
  equals(other: Money) { return other.cents === this.cents; }
}
export class Fee extends Money { isWaived() { return this.isZero(); } }
export class Ctx {
  readonly index = new Index();
  next = new Index();
  readonly spare?: Index;
  readonly price = new Money(1);
  readonly fee = new Fee(2);
  readonly name = 'main';
  readonly tags: string[] = [];
  constructor(readonly clock: Clock) {}
  ready() { return this.index.knows(this.name); }
}
`,
  'src/pass.ts': `
import type { Ctx, Index } from './model';
export function asks(ctx: Ctx) {
  if (ctx.index.knows('a') && (ctx.clock).isPast(1)) return ctx.spare!.knows('b') ? 1 : 2;
}
export function replaced(ctx: Ctx) { if (ctx.next.knows('a')) return 1; }
export function values(ctx: Ctx) {
  if (ctx.price.isZero() || ctx.fee.isWaived()) return 1;
  if (ctx.name.startsWith('a') || ctx.tags.includes('b')) return 2;
}
export function compared(ctx: Ctx, index: Index) {
  if (ctx.index === index || ctx.spare?.knows('a')) return 1;
  if (ctx['clock'].isPast(1)) return 2;
}
export function inspected(ctx: Ctx) { if (ctx.index.size > 1 || ctx.index.knows('a')) return 1; }
export function unknown(ctx: Ctx) { if (ctx.size.isFinite()) return 1; }
`,
  'src/plain.js': `
export class Kept { constructor() { this.index = new Map(); } ready() { return this.index.has('a'); } }
/** @param {Kept} kept */
export function scripted(kept) { if (kept.index.has('a')) return 1; }
`,
};

describe('the objects a holder keeps for good', () => {
  let project: ProjectFacts;

  beforeAll(() => {
    project = factsOfFiles(PASSES);
  });

  it.each([
    ['asks', ['index', 'clock', 'spare'], 4, undefined],
    ['replaced', ['next'], 6, ['next']],
    ['values', ['price', 'fee', 'name', 'tags'], 8, ['price', 'fee', 'name', 'tags']],
    ['compared', ['index', 'spare', 'clock'], 12, ['index', 'spare', 'clock']],
    ['inspected', ['index'], 15, ['index']],
    ['unknown', ['size'], 16, ['size']],
  ])('decides nothing in %s by asking them a question', (name, fields, line, decided) => {
    expect(byId(project.callables, `src/pass.ts#${name}`).reads).toEqual([
      { type: 'src/model.ts#Ctx', fields, line, ...(decided && { decided }) },
    ]);
  });

  it('still decides on a field that a script cannot mark as read-only', () => {
    expect(byId(project.callables, 'src/plain.js#scripted').reads).toEqual([
      { type: 'src/plain.js#Kept', fields: ['index'], line: 4, decided: ['index'] },
    ]);
  });
});
