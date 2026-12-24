import { describe, expect, it } from 'vitest';
import type { Fact } from '../fact-types.mts';
import { goFacts } from './go-structs.mts';
import { jvmClasses, jvmFacts } from './jvm-classes.mts';
import { pythonFacts } from './python-classes.mts';
import { typescriptClasses, typescriptFacts } from './typescript-classes.mts';

function summary(facts: readonly Fact[]): unknown[] {
  return facts.map(({ kind, label, line, width, bounds }) => [kind, label, line, width, bounds]);
}

function sized(max: number | undefined, min?: number, maximum?: number): unknown {
  return { unresolved: false, max, min, maximum };
}

describe('Go struct facts', () => {
  it('reads sizes, column names, text and number rules, and the table name', () => {
    const facts = goFacts(
      'owner.go',
      [
        'type Owner struct {',
        '  Name string `gorm:"column:full_name; type:varchar(30)" validate:"min=2,max=9,len=x"`',
        '  Age int `gorm:"size:3" binding:"lte=120,gte=1"`',
        '  Note string `json:"note"`',
        '}',
        'func (o *Owner) TableName() string { return "people" }',
      ].join('\n'),
    );

    expect(summary(facts)).toStrictEqual([
      ['field', 'Owner.Name', 2, undefined, {}],
      ['column', 'Owner.Name', 2, 30, {}],
      ['validation', 'Owner.Name', 2, undefined, { max: 9, min: 2 }],
      ['field', 'Owner.Age', 3, undefined, {}],
      ['validation', 'Owner.Age', 3, undefined, { maximum: 120 }],
    ]);
    expect(facts.map(({ entities }) => entities)[0]).toStrictEqual(['owner', 'people']);
    expect(facts.map(({ fields }) => fields)[0]).toStrictEqual(['name', 'fullname']);
  });
});

describe('JVM class facts', () => {
  it('reads a generic record, a named column and annotations nested in annotations', () => {
    const facts = jvmFacts(
      jvmClasses(
        'Pair.java',
        [
          'record Pair<T>(@Size(max = 3) String left) {}',
          '@Entity',
          '@NamedQueries(@NamedQuery(name = "q"))',
          'class Owner extends Missing {',
          '  static { init("a;b"); }',
          '  @Column(name = "town", length = 40)',
          '  String city;',
          '  List<String> ids = List.of(String.valueOf(1));',
          '}',
        ].join('\n'),
      ),
    );

    expect(summary(facts)).toStrictEqual([
      ['validation', 'Pair.left', 1, undefined, sized(3)],
      ['field', 'Owner.city', 7, undefined, {}],
      ['column', 'Owner.city', 7, 40, {}],
      ['field', 'Owner.ids', 8, undefined, {}],
    ]);
  });

  it('stops at an inheritance cycle and skips a stray at sign', () => {
    const facts = jvmFacts(
      jvmClasses(
        'Cycle.java',
        'class A extends B {\n  @ (x)\n  @Size(max = 2) String a;\n}\nclass B extends A {}\n',
      ),
    );

    expect(summary(facts)).toStrictEqual([
      ['validation', 'A.a', 3, undefined, sized(2)],
      ['validation', 'B.a', 3, undefined, sized(2)],
    ]);
  });
});

describe('TypeScript class facts', () => {
  it('reads Sequelize string widths and the table named by an option', () => {
    const facts = typescriptFacts(
      typescriptClasses(
        'owner.ts',
        [
          "@Table({ tableName: 'people' })",
          'class Owner {',
          '  @Column(DataType.STRING(20))',
          '  city: string;',
          '  @Column({ length: 4 })',
          '  age: number;',
          '  @Column()',
          '  nick: string;',
          '  plain: string;',
          '}',
        ].join('\n'),
      ),
    );

    expect(summary(facts)).toStrictEqual([
      ['field', 'Owner.city', 4, undefined, {}],
      ['column', 'Owner.city', 4, 20, {}],
      ['field', 'Owner.age', 6, undefined, {}],
      ['field', 'Owner.nick', 8, undefined, {}],
      ['field', 'Owner.plain', 9, undefined, {}],
    ]);
    expect(facts[0]?.entities).toStrictEqual(['owner', 'people']);
  });
});

describe('Python class facts', () => {
  it('reads SQLModel tables, patterns and the bounds that apply', () => {
    const facts = pythonFacts(
      'models.py',
      [
        'class Owner(SQLModel, table=True):',
        '    city: str = Field(max_length=9, min_length=0)',
        '    code: str = Field(regex=r"^a{2,3}$")',
        '    free: str = Field(pattern="a+", le=5)',
        '    wide: str = Field(max_length=9, regex="^a{4}$")',
        '    some: str = Field(regex=r"^a{,3}$")',
        'class Empty:',
        'x = 1',
        'class Last:',
      ].join('\n'),
    );

    expect(summary(facts)).toStrictEqual([
      ['column', 'Owner.city', 2, 9, {}],
      ['validation', 'Owner.city', 2, undefined, { max: 9, min: undefined, maximum: undefined }],
      ['validation', 'Owner.code', 3, undefined, { max: 3, min: 2, maximum: undefined }],
      ['validation', 'Owner.free', 4, undefined, { max: undefined, min: undefined, maximum: 5 }],
      ['column', 'Owner.wide', 5, 9, {}],
      ['validation', 'Owner.wide', 5, undefined, { max: 4, min: 4, maximum: undefined }],
      ['validation', 'Owner.some', 6, undefined, { max: 3, min: undefined, maximum: undefined }],
    ]);
  });
});

describe('the table of a TypeScript entity', () => {
  it('is the string given to its decorator, else its name option', () => {
    const classes = typescriptClasses(
      'entities.ts',
      [
        "@Entity('people')",
        'class Person {',
        '  @Column() name: string;',
        '}',
        "@Table({ tableName: 'animals' })",
        'class Pet {',
        '  @Column() name: string;',
        '}',
      ].join('\n'),
    );

    expect(
      typescriptFacts(classes)
        .filter(({ kind }) => kind === 'field')
        .map(({ label, entities }) => [label, entities]),
    ).toStrictEqual([
      ['Person.name', ['person', 'people']],
      ['Pet.name', ['pet', 'animal']],
    ]);
  });
});
