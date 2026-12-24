import { describe, expect, it } from 'vitest';
import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { isSelfReferencing, primaryProperty, typeormKeyColumn } from '../typeorm-columns.mts';
import { hasPerRowEffects } from '../typeorm-hooks.mts';
import { probed } from '../../../support/test-support/probe.mts';

const DECORATORS = [
  'Column',
  'PrimaryColumn',
  'PrimaryGeneratedColumn',
  'ManyToOne',
  'ManyToMany',
  'Unique',
  'AfterLoad',
  'VersionColumn',
  'UpdateDateColumn',
];
const TYPEORM = DECORATORS.map((name) => `export declare function ${name}(...a: any[]): any;`);

const ENTITIES = [
  "import * as orm from 'typeorm';",
  "import { Column, PrimaryColumn, PrimaryGeneratedColumn, Unique } from 'typeorm';",
  "import { ManyToOne, ManyToMany, AfterLoad, UpdateDateColumn } from 'typeorm';",
  'declare const plain: any;',
  'declare const made: () => any;',
  'declare const options: object;',
  "@Unique(['slug'])",
  "@Unique(['slug', 'name'])",
  '@Unique()',
  '@made()',
  '@plain',
  'export class Item {',
  '  @PrimaryGeneratedColumn() id!: number;',
  "  @orm.Column('varchar') slug!: string;",
  "  @Column({ type: 'text', unique: true }) name!: string;",
  '  @Column({ unique: false, primary: false }) title!: string;',
  "  @Column({ 'generated': true }) seq!: number;",
  "  @Column({ generated: 'uuid' }) uuid!: string;",
  '  @Column({ generated: 1 as any }) odd!: number;',
  '  @Column({ generated: false }) off!: number;',
  '  @Column({ unique: 1 as any }) vague!: string;',
  '  @Column({ type: String }) ctor!: string;',
  '  @Column({ transformer: {} }) turned!: string;',
  '  @Column({ length: 3 }) short!: string;',
  '  @Column(options) shared!: string;',
  "  @Column({ ['type']: 'text' }) computed!: string;",
  '  @Column(...[]) spread!: string;',
  '  @Column({ ...options }) merged!: string;',
  '  @Column() flag!: boolean;',
  '  @Column() @PrimaryColumn() both!: string;',
  '  @plain bare!: string;',
  '  @made() other!: string;',
  '  @Missing() unknown!: string;',
  '  @AfterLoad() loaded(): void {}',
  '  get virtual(): string { return this.slug; }',
  '}',
  'export class Uuid { @PrimaryGeneratedColumn("uuid") id!: string; }',
  'export class Pair { @PrimaryColumn() a!: number; @PrimaryColumn() b!: number; }',
  'export class Node {',
  '  @ManyToOne(() => Node) parent!: Node | null;',
  '}',
  'export class Tree { @ManyToMany(() => Tree) kids!: Tree[]; }',
  'export class Leaf { @ManyToOne(() => Item) item!: Item; @made() self!: Leaf; }',
  'export class Stamp { @UpdateDateColumn() at!: Date; }',
  'export type Mapped = Record<"a", number>;',
].join('\n');

const { typed } = typedIoProject('typeorm-columns', ENTITIES, {}, { typeorm: TYPEORM.join('\n') });
const source = typed("import * as store from './store';\nexport declare const s: typeof store;");
const root = source.filename?.replace(/\/src\/[^/]+$/u, '');

type Checker = NonNullable<ReturnType<typeof typeServices>>['program'] extends {
  getTypeChecker: () => infer C;
}
  ? C
  : never;
type Entity = ReturnType<Checker['getDeclaredTypeOfSymbol']>;

function inStore<Value>(name: string, read: (checker: Checker, entity: Entity) => Value): Value {
  const [value] = probed({ ...source, root }, 'Program', (_node, context) => {
    const program = typeServices(context)?.program;
    const checker = program?.getTypeChecker();
    const file = program?.getSourceFiles().find((each) => each.fileName.endsWith('/store.ts'));
    const module = file === undefined ? undefined : checker?.getSymbolAtLocation(file);
    const exported = module === undefined ? undefined : checker?.getExportsOfModule(module);
    const symbol = exported?.find((each) => each.name === name);
    return checker === undefined || symbol === undefined
      ? undefined
      : read(checker, checker.getDeclaredTypeOfSymbol(symbol));
  });
  if (value === undefined) {
    throw new TypeError(`Nothing read for ${name}.`);
  }
  return value;
}

const NONE = 'none';

function column(property: string, dependencies: readonly string[] = [], name = 'Item') {
  return inStore(name, (checker, entity) => {
    const found = typeormKeyColumn(checker, entity, {
      property,
      dependencies: new Set(dependencies),
    });
    return found ?? NONE;
  });
}

const key = (type: 'string' | 'number', comparable: boolean, primary = false, unique = false) => ({
  primary,
  unique,
  type,
  comparable,
});

describe('typeormKeyColumn', () => {
  it.each([
    ['id', key('number', true, true)],
    ['slug', key('string', true, false, true)],
    ['name', key('string', true, false, true)],
    ['title', key('string', true)],
    ['seq', key('number', false)],
    ['uuid', key('string', false)],
    ['turned', key('string', false)],
    ['short', key('string', true)],
  ])('describes %s', (property, expected) => {
    expect(column(property)).toStrictEqual(expected);
  });

  it.each([
    'odd',
    'off',
    'vague',
    'ctor',
    'shared',
    'computed',
    'spread',
    'merged',
    'flag',
    'both',
    'bare',
    'other',
    'unknown',
    'loaded',
    'virtual',
    'nothing',
  ])('knows no key column %s', (property) => {
    expect(column(property)).toStrictEqual(NONE);
  });

  it('does not compare a string under a case folding driver', () => {
    expect(column('title', ['mysql2'])).toStrictEqual(key('string', false));
  });

  it('does not compare a generated uuid', () => {
    expect(column('id', [], 'Uuid')).toStrictEqual(key('string', false, true));
  });

  it('does not call one part of a composite key primary', () => {
    expect(column('a', [], 'Pair')).toStrictEqual(key('number', true));
  });
});

describe('primaryProperty', () => {
  it.each([
    ['Item', 'id'],
    ['Pair', NONE],
  ])('finds the one primary column of %s', (name, primary) => {
    expect(
      inStore(name, (checker, entity) => primaryProperty(checker, entity) ?? NONE),
    ).toStrictEqual(primary);
  });
});

describe('isSelfReferencing', () => {
  it.each([
    ['Node', true],
    ['Tree', true],
    ['Leaf', false],
  ])('judges %s', (name, self) => {
    expect(inStore(name, isSelfReferencing)).toStrictEqual(self);
  });
});

describe('hasPerRowEffects', () => {
  it.each([
    ['Item', true, true],
    ['Stamp', true, false],
    ['Stamp', false, true],
    ['Mapped', false, false],
  ])('judges %s with unique keys %s', (name, unique, effects) => {
    expect(
      inStore(name, (checker, entity) => hasPerRowEffects(checker, entity, unique)),
    ).toStrictEqual(effects);
  });
});
