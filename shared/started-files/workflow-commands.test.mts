import { describe, expect, it } from 'vitest';
import { parseWithModule } from '../values/parse-module.mts';
import { workflowCommands } from './workflow-commands.mts';

describe('parseWithModule', () => {
  it('parses text with the parse function of the named module', () => {
    expect(parseWithModule('node:querystring', 'a=1&b=2')).toEqual({ a: '1', b: '2' });
  });

  it('refuses a module that has no parse function', () => {
    expect(() => parseWithModule('node:os', 'a')).toThrow('node:os has no parse function');
  });
});

describe('workflowCommands', () => {
  const WORKFLOW = [
    'defaults:',
    '  run:',
    '    working-directory: app',
    'jobs:',
    '  build:',
    '    steps:',
    '      - run: npm test',
    '      - run: npm run lint',
    '        working-directory: other/./sub',
    '      - uses: actions/checkout',
    '  deploy:',
    '    defaults:',
    '      run:',
    '        working-directory: .',
    '    steps:',
    '      - run: make',
  ].join('\n');

  it('reads each run step with its working directory, a job default or the workflow default', () => {
    expect(workflowCommands(WORKFLOW)).toEqual([
      { command: 'npm test', directory: 'app' },
      { command: 'npm run lint', directory: 'other/sub' },
      { command: 'make', directory: '' },
    ]);
  });

  it('puts a step with no working directory at the project root', () => {
    expect(workflowCommands('jobs:\n  a:\n    steps:\n      - run: ls')).toEqual([
      { command: 'ls', directory: '' },
    ]);
  });

  it('reads nothing from malformed YAML or from jobs that are not a mapping', () => {
    expect(workflowCommands('jobs: [')).toEqual([]);
    expect(workflowCommands('jobs: 3')).toEqual([]);
  });
});
