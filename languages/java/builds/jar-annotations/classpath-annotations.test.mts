import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { writeJar } from '../../adapters/spring/unbound-keys/test-support/metadata-jar.mts';
import { classpathAnnotations, jarAnnotationsOf } from './classpath-annotations.mts';
import { EMPTY_ANNOTATIONS } from './jar-annotations.mts';
import { annotatedClass } from './test-support/annotated-class.mts';

const COMPONENT = 'org/springframework/stereotype/Component';
const CONDITION = 'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
const VALUE = 'org/springframework/beans/factory/annotation/Value';
const PROPERTIES = 'org/springframework/boot/context/properties/ConfigurationProperties';

const SUFFIX = '.annotations.json';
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
});

function conditionalJar(): string {
  const file = path.join(scratch(), 'library.jar');
  writeJar(file, {
    'com/lib/Queue.class': annotatedClass({
      name: 'com/lib/Queue',
      onClass: [{ type: CONDITION, strings: { value: 'feature.queue.enabled' } }],
    }),
    'com/lib/Plain.class': annotatedClass({ name: 'com/lib/Plain' }),
  });
  return file;
}

function storedFile(shared: string): string {
  const folder = path.join(shared, 'jar-facts-1');
  return path.join(folder, readdirSync(folder).find((name) => name.endsWith(SUFFIX)) ?? '');
}

describe('stored jar annotation facts', () => {
  it('reads a condition without a prefix and a class without annotations', () => {
    expect(jarAnnotationsOf(conditionalJar(), undefined).conditions).toEqual([
      ['', ['feature.queue.enabled']],
    ]);
  });

  it('uses the shared build folder of the run when none is given', () => {
    const shared = scratch();
    const jar = conditionalJar();
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);
    const first = jarAnnotationsOf(jar);
    expect(readdirSync(path.join(shared, 'jar-facts-1'))).toHaveLength(1);
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '');
    expect(jarAnnotationsOf(jar)).toEqual(first);
  });

  it('has no facts for a jar that is missing or not an archive', () => {
    const root = scratch();
    writeFileSync(path.join(root, 'broken.jar'), 'not a zip');
    expect(jarAnnotationsOf(path.join(root, 'missing.jar'), root)).toEqual(EMPTY_ANNOTATIONS);
    expect(jarAnnotationsOf(path.join(root, 'broken.jar'), root)).toEqual(EMPTY_ANNOTATIONS);
  });

  it.each([
    ['text that is not JSON', 'not json'],
    [
      'a table that is not text lists',
      '{"metas":{"a":[1]},"conditions":[],"values":[],"prefixes":[]}',
    ],
    ['a condition that is not a pair', '{"metas":{},"conditions":[1],"values":[],"prefixes":[]}'],
    [
      'a condition with a prefix that is not text',
      '{"metas":{},"conditions":[[1,[]]],"values":[],"prefixes":[]}',
    ],
    [
      'a condition with names that are not text',
      '{"metas":{},"conditions":[["p",[1]]],"values":[],"prefixes":[]}',
    ],
    ['values that are not text', '{"metas":{},"conditions":[],"values":[1],"prefixes":[]}'],
    ['prefixes that are not text', '{"metas":{},"conditions":[],"values":[],"prefixes":[1]}'],
    [
      'a metas field that is not an object',
      '{"metas":null,"conditions":[],"values":[],"prefixes":[]}',
    ],
  ])('reads the jar again when the stored file holds %s', (_name, text) => {
    const shared = scratch();
    mkdirSync(shared, { recursive: true });
    const jar = conditionalJar();
    const first = jarAnnotationsOf(jar, shared);
    writeFileSync(storedFile(shared), text);
    expect(jarAnnotationsOf(jar, shared)).toEqual(first);
  });

  it('takes the stored facts of a jar without reading it again', () => {
    const shared = scratch();
    const jar = conditionalJar();
    jarAnnotationsOf(jar, shared);
    writeFileSync(
      storedFile(shared),
      JSON.stringify({ metas: {}, conditions: [['p', ['n']]], values: [], prefixes: [] }),
    );
    expect(jarAnnotationsOf(jar, shared).conditions).toEqual([['p', ['n']]]);
  });
});
