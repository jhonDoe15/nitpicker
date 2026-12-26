import { describe, expect, it } from 'vitest';
import { fn, klass, parameter, property, type Loose } from '../../../test-support/loose-facts.mts';
import { scope, sourceFile } from '../../test-support/spring-test-facts.mts';
import { COLUMN_RULES } from '../columns.mts';
import { ENTITY_RULES } from '../entities.mts';
import { annotation, imported, reportedBy } from './test-support/data-findings.mts';

const PERSISTENCE = 'jakarta.persistence';
const ENTITY = `${PERSISTENCE}.Entity`;
const OWNER = 'Swatch';
const CONVERTER = `${PERSISTENCE}.Converter`;
const SIZE_CONVERTER = 'SizeConverter';
const ENUM = 'Tone';
const BASE = 'Base';
const AUTO_APPLY = { '': 'true' };
const entityClass = (overrides: Loose = {}) =>
  klass(OWNER, { annotations: [annotation(ENTITY)], ...overrides });

function columnsOf(classes: Loose[], overrides: Loose): string[] {
  const source = sourceFile({
    imports: imported(
      ENTITY,
      `${PERSISTENCE}.ElementCollection`,
      `${PERSISTENCE}.Enumerated`,
      `${PERSISTENCE}.GeneratedValue`,
    ),
    classes: [klass(ENUM, { kind: 'enum' }), ...classes],
    ...overrides,
  });
  return reportedBy(COLUMN_RULES, source);
}

describe('JpaEnumString on Kotlin columns', () => {
  it('derives no converted type from a converter whose generic base gets no type argument', () => {
    const converters = [
      klass(BASE, {
        typeBounds: [{ name: 'E' }],
        supers: ['AttributeConverter'],
        genericSupers: ['AttributeConverter<E, String>'],
      }),
      klass(SIZE_CONVERTER, {
        annotations: [annotation(CONVERTER, AUTO_APPLY)],
        supers: [BASE],
      }),
    ];

    expect(
      columnsOf([...converters, entityClass()], {
        properties: [property('tone', OWNER, { type: ENUM, line: 3 })],
      }),
    ).toEqual(['JpaEnumString:Swatch.tone:value @3']);
  });

  it('derives the converted type from the argument a converter passes to its generic base', () => {
    const converters = [
      klass(BASE, {
        typeBounds: [{ name: 'E' }],
        supers: ['AttributeConverter'],
        genericSupers: ['AttributeConverter<E, String>'],
      }),
      klass('ToneConverter', {
        annotations: [annotation(CONVERTER, AUTO_APPLY)],
        supers: [BASE],
        genericSupers: ['Base<Tone>'],
      }),
    ];

    expect(
      columnsOf([...converters, entityClass()], {
        properties: [property('tone', OWNER, { type: ENUM })],
      }),
    ).toEqual([]);
  });

  it('reports the enum values of a map element collection unless they are stored as strings', () => {
    const collection = annotation(`${PERSISTENCE}.ElementCollection`);
    const asString = annotation(`${PERSISTENCE}.Enumerated`, { '': 'EnumType.STRING' });
    const map = (name: string, line: number, entries: Loose[]) =>
      property(name, OWNER, { type: 'Map<String, Tone>', line, annotationEntries: entries });

    expect(
      columnsOf([entityClass()], {
        properties: [map('tones', 3, [collection]), map('named', 4, [collection, asString])],
      }),
    ).toEqual(['JpaEnumString:Swatch.tones:value @3']);
  });
});

describe('JpaIdentityHashCode on Kotlin entities', () => {
  const id = property('id', OWNER, {
    type: 'Long',
    annotationEntries: [annotation(`${PERSISTENCE}.GeneratedValue`)],
  });
  const hashed = (reads: Loose) =>
    columnsOf([entityClass()], {
      properties: [id],
      functions: [fn('hashCode', { owner: OWNER, line: 5 })],
      scopes: [scope(0, 'fun', { name: 'hashCode', line: 5, ...reads })],
    });

  it('reports a hashCode that reads the generated id and accepts one that reads nothing', () => {
    expect(hashed({ reads: ['id'] })).toEqual(['JpaIdentityHashCode:Swatch.hashCode @5']);
    expect(hashed({})).toEqual([]);
  });
});

describe('JpaManyToManySet on Kotlin entities', () => {
  it('takes the collection type from the initializer of an untyped property', () => {
    const manyToMany = annotation(`${PERSISTENCE}.ManyToMany`);
    const untyped = (name: string, initializer: string, line: number) =>
      property(name, OWNER, {
        type: undefined,
        initializer,
        line,
        annotationEntries: [manyToMany],
      });
    const source = sourceFile({
      imports: imported(ENTITY, `${PERSISTENCE}.ManyToMany`),
      classes: [entityClass({ open: true, primaryParameters: [parameter('name', 'String')] })],
      properties: [untyped('tags', 'ArrayList', 3), untyped('labels', 'HashSet', 4)],
    });

    expect(
      reportedBy(ENTITY_RULES, source).filter((line) => line.startsWith('JpaManyToManySet')),
    ).toEqual(['JpaManyToManySet:Swatch.tags @3']);
  });
});
