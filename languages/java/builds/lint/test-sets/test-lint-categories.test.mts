import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import {
  compileClasses,
  createTemporaries,
  javaPlan,
  lint,
  warningHeaders,
  writeFiles,
} from '../test-support/lint-project.mts';

const temporaries = createTemporaries();
afterEach(() => {
  temporaries.remove();
});

it('leaves deprecation out of the test lint and keeps removal', () => {
  const head = temporaries.directory();
  const body = [
    'package demo;',
    'class Old {',
    '  void run() {',
    '    new java.util.Date(2020, 1, 1);',
    '    new Integer(1);',
    '  }',
    '}',
    '',
  ].join('\n');
  writeFiles(head, {
    'src/main/java/demo/A.java': 'package demo;\nclass A {}\n',
    'src/test/java/demo/Old.java': body,
  });
  const plan = javaPlan(head);
  compileClasses(plan);
  const test = {
    name: 'test',
    sources: [path.join(head, 'src/test/java/demo/Old.java')],
    generatedSources: [],
    classDirectory: path.join(head, 'target/test-classes'),
    classpath: [plan.classDirectory],
    processorPath: [],
    compiler: plan.compiler,
  };
  lint({ ...plan, tests: [test] }, undefined);
  const rules = warningHeaders(
    readFileSync(path.join(head, 'target/nitpicker/javac-lint-test.txt'), 'utf8').split('\n'),
  ).map((header) => /\[(\w+)\]/u.exec(header)?.[1]);

  expect(rules).toEqual(['removal']);
});
