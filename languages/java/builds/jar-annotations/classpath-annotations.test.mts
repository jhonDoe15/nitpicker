import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeJar } from '../../adapters/spring/unbound-keys/test-support/metadata-jar.mts';
import { classpathAnnotations, jarAnnotationsOf } from './classpath-annotations.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { jarKey } from '../jar-facts/jar-store.mts';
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
  vi.unstubAllEnvs();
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

  it('keeps a condition without a prefix and skips classes that carry no runtime annotations', () => {
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: CONDITION, strings: { value: 'feature.queue.enabled' } }],
      }),
      'com/lib/Plain.class': Buffer.from('plain bytes'),
    });
    expect(classpathAnnotations([jar]).conditions).toEqual([['', ['feature.queue.enabled']]]);
  });

  it('reads the shared build folder named by the environment', () => {
    const shared = scratch();
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: PROPERTIES, strings: { prefix: 'feature.pool' } }],
      }),
    });
    expect(jarAnnotationsOf(jar).prefixes).toEqual(['feature.pool']);
    expect(readdirSync(path.join(shared, 'jar-facts-1'))).toHaveLength(1);
  });

  it('has no facts for a jar that cannot be read, and keeps nothing of it', () => {
    const shared = scratch();
    const file = path.join(scratch(), 'broken.jar');
    writeFileSync(file, 'not a zip');
    expect(jarAnnotationsOf(file, shared)).toEqual({
      metas: {},
      conditions: [],
      values: [],
      prefixes: [],
    });
    expect(existsSync(path.join(shared, 'jar-facts-1'))).toBe(false);
  });

  const VALID = { metas: {}, conditions: [], values: [], prefixes: [] };

  it.each([
    { ...VALID, metas: { 'com/lib/A': [1] } },
    { ...VALID, conditions: 'x' },
    { ...VALID, conditions: [['feature']] },
    { ...VALID, conditions: [['feature', [1]]] },
    { ...VALID, conditions: [[1, ['a']]] },
    { ...VALID, conditions: [{}] },
    { ...VALID, values: [1] },
    { ...VALID, prefixes: 'x' },
    { ...VALID, metas: 'x' },
  ])('reads the jar again when the stored facts %j do not fit', (stored) => {
    const shared = scratch();
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: PROPERTIES, strings: { prefix: 'feature.pool' } }],
      }),
    });
    jarAnnotationsOf(jar, shared);
    const folder = path.join(shared, 'jar-facts-1');
    writeFileSync(path.join(folder, readdirSync(folder)[0] ?? ''), JSON.stringify(stored));
    expect(jarAnnotationsOf(jar, shared).prefixes).toEqual(['feature.pool']);
  });

  it('uses the stored facts of a jar that fit', () => {
    const shared = scratch();
    const jar = jarWith({});
    const key = jarKey(jar) ?? '';
    const folder = path.join(shared, 'jar-facts-1');
    mkdirSync(folder, { recursive: true });
    const stored = {
      metas: { 'com/lib/A': ['com/lib/B'] },
      conditions: [['feature', ['enabled']]],
      values: ['${x}'],
      prefixes: ['p'],
    };
    writeFileSync(path.join(folder, `${key}.annotations.json`), JSON.stringify(stored));
    expect(jarAnnotationsOf(jar, shared)).toEqual(stored);
  });
});
