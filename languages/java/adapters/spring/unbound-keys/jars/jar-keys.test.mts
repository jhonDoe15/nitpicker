import { afterEach, describe, expect, it } from 'vitest';
import { annotatedClass } from '../../../../builds/jar-annotations/test-support/annotated-class.mts';
import { scratchProjects } from '../test-support/unbound-project.mts';

const CONDITION = 'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
const VALUE = 'org/springframework/beans/factory/annotation/Value';
const PROPERTIES = 'org/springframework/boot/context/properties/ConfigurationProperties';
const PROPERTIES_FILE = 'src/main/resources/application.properties';

const projects = scratchProjects();

afterEach(projects.remove);

function unbound(line: number, key: string, hint: string): string {
  return `${PROPERTIES_FILE}:${String(line)} ${key} binds to no property, so Spring ignores it; did you mean ${hint}?`;
}

function queueJar(): Record<string, Record<string, Buffer>> {
  return {
    'queue.jar': {
      'com/lib/QueueConfiguration.class': annotatedClass({
        name: 'com/lib/QueueConfiguration',
        onClass: [
          { type: CONDITION, strings: { prefix: 'spring.datasource', name: ['custom-flag'] } },
          { type: PROPERTIES, strings: { prefix: 'spring.jpa.extra' } },
        ],
        onField: [{ type: VALUE, strings: { value: '${spring.datasource.pool-hint:50}' } }],
      }),
    },
  };
}

describe('spring/unbound-property with keys that class path jars read', () => {
  it('accepts keys that dependency jars read by conditions, placeholders and configuration properties', () => {
    const files = {
      [PROPERTIES_FILE]: [
        'spring.datasource.url=jdbc:h2:mem:shop',
        'spring.datasource.custom-flag=false',
        'spring.datasource.pool-hint=50',
        'spring.jpa.extra.size=4',
      ].join('\n'),
    };
    expect(projects.problemsIn(files)).toHaveLength(3);
    expect(projects.problemsIn(files, { libraries: queueJar() })).toEqual([]);
  });

  it('still reports a misspelled key next to the keys a jar reads', () => {
    expect(
      projects.problemsIn(
        {
          [PROPERTIES_FILE]: [
            'spring.datasource.custom-flg=false',
            'spring.datasource.pool-hints=50',
          ].join('\n'),
        },
        { libraries: queueJar() },
      ),
    ).toEqual([
      unbound(1, 'spring.datasource.custom-flg', 'spring.datasource.custom-flag'),
      unbound(2, 'spring.datasource.pool-hints', 'spring.datasource.pool-hint'),
    ]);
  });

  it('accepts a condition key that a jar names without a prefix', () => {
    const libraries = {
      'flags.jar': {
        'com/lib/FlagConfiguration.class': annotatedClass({
          name: 'com/lib/FlagConfiguration',
          onClass: [{ type: CONDITION, strings: { name: ['spring.datasource.bare-flag'] } }],
        }),
      },
    };
    const files = { [PROPERTIES_FILE]: 'spring.datasource.bare-flag=true\n' };

    expect(projects.problemsIn(files)).toHaveLength(1);
    expect(projects.problemsIn(files, { libraries })).toEqual([]);
  });
});
