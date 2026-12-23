import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { writeJar } from '../../../adapters/spring/unbound-keys/test-support/metadata-jar.mts';
import { classpathAnnotations } from '../classpath-annotations.mts';
import { scanJarAnnotations } from '../jar-annotations.mts';
import { annotatedClass } from '../test-support/annotated-class.mts';
import { annotationsFromEngine } from './engine-annotations.mts';

const CONDITION = 'org/springframework/boot/autoconfigure/condition/ConditionalOnProperty';
const VALUE = 'org/springframework/beans/factory/annotation/Value';
const PROPERTIES = 'org/springframework/boot/context/properties/ConfigurationProperties';
const COMPONENT = 'org/springframework/stereotype/Component';

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function jarWith(files: Record<string, Buffer | string>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-annotations-'));
  roots.push(root);
  const file = path.join(root, 'library.jar');
  writeJar(file, files);
  return file;
}

function library(extra: Record<string, Buffer | string> = {}): string {
  return jarWith({
    'com/lib/Stereotype.class': annotatedClass({
      name: 'com/lib/Stereotype',
      annotationType: true,
      onClass: [{ type: COMPONENT }],
    }),
    'com/lib/Queue.class': annotatedClass({
      name: 'com/lib/Queue',
      onClass: [
        { type: CONDITION, strings: { value: 'feature.value', name: ['one', 'two'] } },
        { type: PROPERTIES, strings: { value: 'feature.value', prefix: 'feature.pool' } },
      ],
      onField: [{ type: VALUE, strings: { value: '${feature.batch:50}' } }],
    }),
    'com/lib/Broken.class': Buffer.from('no annotations here'),
    ...extra,
  });
}

const engine = findEngine(process.env);

describe('annotation facts from the engine', () => {
  it.skipIf(engine === undefined)('reads what Node reads from the same jars', () => {
    const jars = [library(), library({ 'META-INF/spring-configuration-metadata.json': '{}' })];
    const found = annotationsFromEngine(jars);

    for (const jar of jars) {
      expect(found.get(jar)).toEqual(scanJarAnnotations(jar));
    }
  });

  it('asks only for the jars it has no facts of, and leaves them to Node when the engine fails', () => {
    const jar = library();
    const calls: string[][] = [];
    const logged: string[] = [];
    const options = {
      environment: { NITPICKER_ENGINE: process.execPath },
      run: (argumentList: readonly string[]) => {
        calls.push([...argumentList]);
        return { status: 2, stdout: '', stderr: 'no' };
      },
      log: { write: (text: string) => logged.push(text) },
    };

    expect(classpathAnnotations([jar], undefined, options).prefixes).toEqual([
      'feature.pool',
      'feature.value',
    ]);
    expect(calls.map(([command]) => command)).toEqual(['java-jar-annotations']);
    expect(logged).toEqual([
      'nitpicker: the engine did not read the jar annotations, Node does: no\n',
    ]);
  });

  it('names the exit status of a failed call that says nothing', () => {
    const logged: string[] = [];
    const found = annotationsFromEngine([library()], {
      environment: { NITPICKER_ENGINE: process.execPath },
      run: () => ({ status: 101, stdout: '', stderr: '' }),
      log: { write: (text: string) => logged.push(text) },
    });

    expect(found.size).toBe(0);
    expect(logged).toEqual([
      'nitpicker: the engine did not read the jar annotations, Node does: exit status 101\n',
    ]);
  });

  it.skipIf(engine === undefined)('leaves a jar with a string it cannot hold to Node', () => {
    const jar = jarWith({
      'com/lib/Queue.class': annotatedClass({
        name: 'com/lib/Queue',
        onClass: [{ type: PROPERTIES, strings: { prefix: 'feature.\uFFFD' } }],
      }),
    });

    expect(annotationsFromEngine([jar]).size).toBe(0);
    expect(classpathAnnotations([jar]).prefixes).toEqual(['feature.\uFFFD']);
  });
});
