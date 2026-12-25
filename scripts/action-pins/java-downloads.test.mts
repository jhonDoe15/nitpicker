import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { parse } from 'yaml';
import { fieldsOf, listOf } from '../json/fields.mts';

const repositoryRoot = path.join(import.meta.dirname, '../..');
const workflows = path.join(repositoryRoot, '.github/workflows');

function setupJavaInputs(file: string): unknown[] {
  const workflow: unknown = parse(readFileSync(path.join(workflows, file), 'utf8'));
  return Object.values(fieldsOf(fieldsOf(workflow)?.['jobs']) ?? {})
    .flatMap((job) => listOf(fieldsOf(job)?.['steps']))
    .map((step) => fieldsOf(step))
    .filter((step) => String(step?.['uses']).startsWith('actions/setup-java@'))
    .map((step) => step?.['with']);
}

it('fails every workflow whose JDK download has a bad signature', () => {
  const checked = readdirSync(workflows)
    .flatMap(setupJavaInputs)
    .map((inputs) => fieldsOf(inputs)?.['verify-signature']);

  expect(new Set(checked)).toEqual(new Set([true]));
});

it('takes every JDK image by digest', () => {
  const images = readFileSync(path.join(repositoryRoot, 'Dockerfile'), 'utf8')
    .split('\n')
    .filter((line) => /^FROM \S*(?:temurin|jdk)/u.test(line));

  expect(images).toHaveLength(3);
  expect(images.filter((line) => !/@sha256:[\da-f]{64} AS /u.test(line))).toEqual([]);
});
