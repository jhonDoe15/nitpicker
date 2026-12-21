import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeJar } from '../../adapters/spring/unbound-keys/test-support/metadata-jar.mts';
import { classpathAnnotations, jarAnnotationsOf } from './classpath-annotations.mts';
import { annotatedClass } from './test-support/annotated-class.mts';

const COMPONENT = 'org/springframework/stereotype/Component';
const CONDITION = 'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
const VALUE = 'org/springframework/beans/factory/annotation/Value';
const PROPERTIES = 'org/springframework/boot/context/properties/ConfigurationProperties';

const roots: string[] = [];

function scratch(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jar-annotations-'));
  roots.push(root);
  return root;
}

function jarWith(files: Record<string, Buffer | string>): string {
  const file = path.join(scratch(), 'library.jar');
  writeJar(file, files);
  return file;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('jar annotation facts', () => {
  it('records the meta-annotations of annotation types only', () => {
    const jar = jarWith({
      'com/lib/Stereotype.class': annotatedClass({
        name: 'com/lib/Stereotype',
        annotationType: true,
        onClass: [{ type: COMPONENT }],
      }),
      'com/lib/Plain.class': annotatedClass({
        name: 'com/lib/Plain',
        onClass: [{ type: COMPONENT }],
      }),
    });
    expect(classpathAnnotations([jar]).metas).toEqual(
      new Map([['com.lib.Stereotype', ['org.springframework.stereotype.Component']]]),
    );
  });

  it('reads the keys of conditions, values and configuration properties from class and field annotations', () => {
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [
          { type: CONDITION, strings: { prefix: 'feature.queue', name: ['enabled'] } },
          { type: PROPERTIES, strings: { prefix: 'feature.pool' } },
        ],
        onField: [{ type: VALUE, strings: { value: '${feature.queue.batch:50}' } }],
      }),
    });
    expect(classpathAnnotations([jar])).toEqual({
      metas: new Map(),
      conditions: [['feature.queue', ['enabled']]],
      values: ['${feature.queue.batch:50}'],
      prefixes: ['feature.pool'],
    });
  });

  it('leaves out the keys of a jar that ships its own configuration metadata but keeps its stereotypes', () => {
    const jar = jarWith({
      'META-INF/spring-configuration-metadata.json': '{}',
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: CONDITION, strings: { name: 'feature.queue.enabled' } }],
      }),
      'com/lib/Stereotype.class': annotatedClass({
        name: 'com/lib/Stereotype',
        annotationType: true,
        onClass: [{ type: COMPONENT }],
      }),
    });
    const found = classpathAnnotations([jar]);
    expect(found.conditions).toEqual([]);
    expect([...found.metas.keys()]).toEqual(['com.lib.Stereotype']);
  });

  it('reads annotation elements named like members of Object', () => {
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: PROPERTIES, strings: { constructor: 'x', prefix: 'feature.pool' } }],
      }),
    });
    expect(classpathAnnotations([jar]).prefixes).toEqual(['feature.pool']);
  });

  it('reads a jar once per shared build folder and ignores damaged classes and unreadable jars', () => {
    const shared = scratch();
    const jar = jarWith({
      'com/lib/Broken.class': Buffer.from('not a class RuntimeVisible'),
      'com/lib/Stereotype.class': annotatedClass({
        name: 'com/lib/Stereotype',
        annotationType: true,
        onClass: [{ type: COMPONENT }],
      }),
    });
    const first = jarAnnotationsOf(jar, shared);
    writeJar(path.join(shared, 'other.jar'), {});
    expect(jarAnnotationsOf(jar, shared)).toEqual(first);
    expect(Object.keys(first.metas)).toEqual(['com/lib/Stereotype']);
    expect(classpathAnnotations([path.join(shared, 'missing.jar'), jar]).metas.size).toBe(1);
  });
});
