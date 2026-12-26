import { afterEach, expect, it } from 'vitest';
import type { SideLane } from '../typed/process-types.mts';
import { runPythonTools } from '../../python-tools.mts';
import {
  contextFor,
  project,
  restoreTemporaryState,
} from '../test-support/python-tools-project.mts';

function recordingLane(events: string[]): SideLane {
  return {
    begin({ args }) {
      events.push(...stepOf(args));
      return () => {
        events.push('rules finished');
        return undefined;
      };
    },
    stop: () => {
      events.push('stop');
    },
  };
}

afterEach(restoreTemporaryState);

function stepOf(args: readonly string[]): string[] {
  const line = args.join(' ');
  return [
    ['run --rcfile', 'tests'],
    ['nitpicker_rules.py', 'rules'],
    ['--config-file', 'types'],
    ['facts-request.json', 'facts'],
  ].flatMap(([part = '', name = '']) => (line.includes(part) ? [name] : []));
}

it('begins the rules script after the tests and finishes it after the rest', () => {
  const events: string[] = [];
  const root = project({ 'src/demo/a.py': '', 'tests/test_a.py': '' });
  const { context } = contextFor(root);
  const { spawn } = context;
  const watched: typeof spawn = (command, args, options) => {
    events.push(...stepOf(args));
    return spawn?.(command, args, options) ?? { status: 0, stdout: '', stderr: '' };
  };

  expect(runPythonTools({ ...context, spawn: watched }, recordingLane(events))).toEqual([]);

  expect(events).toEqual(['tests', 'rules', 'types', 'facts', 'rules finished', 'rules', 'stop']);
});
