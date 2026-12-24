import { describe, expect, it } from 'vitest';
import { yamlDocuments } from '../../../../core/tooling/yaml/yaml-documents.mts';
import type { Fact } from '../fact-types.mts';
import { specFacts } from './openapi-limits.mts';

function summary(facts: readonly Fact[]): unknown[] {
  return facts.map(({ label, line, bounds }) => [label, line, bounds.max]);
}

const STRING = { type: 'string', maxLength: 5 };

describe('the limits an API specification states', () => {
  it('follows allOf references and inline parts, once each', () => {
    const facts = specFacts(
      'api.yml',
      [
        'components:',
        '  schemas:',
        '    Base:',
        '      allOf:',
        "        $ref: '#/components/schemas/Owner'",
        '      properties:',
        '        city:',
        '          type: string',
        '          maxLength: 4',
        '    Owner:',
        '      allOf:',
        "        - $ref: '#/components/schemas/Base'",
        '        - properties: {name: {type: string, pattern: "^a{3}$"}}',
        '        - properties: 3',
        '        - $ref: 7',
        '      properties:',
        '        tags:',
        '          type: array',
        '        bare: true',
      ].join('\n'),
      yamlDocuments,
    );

    expect(summary(facts)).toStrictEqual([
      ['Base.name', 3, 3],
      ['Base.city', 7, 4],
      ['Owner.name', 10, 3],
      ['Owner.city', 10, 4],
    ]);
  });

  it('reads the definitions and the titled root of a JSON schema', () => {
    const facts = specFacts(
      'owner.json',
      JSON.stringify({ title: 'Root', properties: { a: STRING }, definitions: { D: {} } }),
    );

    expect(summary(facts)).toStrictEqual([['Root.a', 1, 5]]);
  });

  it('reads a titled schema whose schema table is not an object', () => {
    const facts = specFacts(
      'owner.json',
      JSON.stringify({ title: 'Root', properties: { a: STRING }, definitions: 3 }),
    );

    expect(summary(facts)).toStrictEqual([['Root.a', 1, 5]]);
  });

  it.each(['[1]', '{"title": "Empty"}', '{'])('states no limit for %s', (text) => {
    expect(specFacts('owner.json', text)).toEqual([]);
  });
});
