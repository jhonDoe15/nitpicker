import { describe, expect, it } from 'vitest';
import { composed } from '../edits/text-edits.mts';
import { inMemory, memoryContext } from '../test-support/memory-project.mts';
import { planMessage } from './dev-dependency.mts';
import { moveToDependencies } from './manifest-move.mts';

function moved(text: string): string | undefined {
  const edits = moveToDependencies('package.json', text, 'pad');
  return edits === undefined ? undefined : composed(text, edits);
}

function lines(...parts: string[]): string {
  return `${parts.join('\n')}\n`;
}

describe('moveToDependencies', () => {
  it('fills an empty dependencies object', () => {
    const text = lines('{', '  "dependencies": {},', '  "devDependencies": { "pad": "1" }', '}');

    expect(moved(text)).toBe(
      lines('{', '  "dependencies": {', '  "pad": "1"', '  },', '  "devDependencies": {}', '}'),
    );
  });

  it('appends to dependencies that are not sorted and removes the last entry', () => {
    const text = lines(
      '{',
      '  "dependencies": {',
      '    "z": "1",',
      '    "a": "1"',
      '  },',
      '  "devDependencies": {',
      '    "other": "1",',
      '    "pad": "2"',
      '  }',
      '}',
    );

    expect(moved(text)).toBe(
      lines(
        '{',
        '  "dependencies": {',
        '    "z": "1",',
        '    "a": "1",',
        '    "pad": "2"',
        '  },',
        '  "devDependencies": {',
        '    "other": "1"',
        '  }',
        '}',
      ),
    );
  });

  it('keeps the Windows line endings of the manifest', () => {
    const text = '{\r\n  "devDependencies": { "pad": "1" }\r\n}\r\n';

    expect(moved(text)).toBe(
      '{\r\n  "dependencies": {\r\n  "pad": "1"\r\n  },\r\n  "devDependencies": {}\r\n}\r\n',
    );
  });

  it.each([
    '[]',
    '',
    '{}',
    '{ "devDependencies": [] }',
    '{ "devDependencies": {} }',
    '{ "devDependencies": { "pad": "1" }, "dependencies": 1 }',
  ])('moves nothing in %j', (text) => {
    expect(moveToDependencies('package.json', text, 'pad')).toBeUndefined();
  });
});

describe('the dev dependency plan', () => {
  const MESSAGE = 'pad is only a devDependency';

  function plan(message: string, manifest: string | undefined) {
    const root = `${import.meta.dirname}/../../../../..`;
    const context = memoryContext({}, { projectRoot: root, read: () => manifest });
    return inMemory({}, (project) =>
      planMessage({
        context,
        project,
        name: 'src/a.ts',
        message: { messageId: undefined, message, line: 1, start: 0, end: undefined },
      }),
    );
  }

  const declined = {
    declined: 'package.json has no devDependencies entry for pad that --fix can move',
  };

  it.each([
    ['cannot be read', undefined],
    ['has a comment', '{ /* pinned */ "devDependencies": { "pad": "1" } }'],
  ])('declines when the manifest %s', (_name, manifest) => {
    expect(plan(MESSAGE, manifest)).toEqual(declined);
  });

  it('leaves a file with no manifest above it', () => {
    const context = memoryContext({}, { projectRoot: '/nitpicker-no-such-project' });
    const planned = inMemory({}, (project) =>
      planMessage({
        context,
        project,
        name: 'src/a.ts',
        message: { messageId: undefined, message: MESSAGE, line: 1, start: 0, end: undefined },
      }),
    );

    expect(planned).toBeUndefined();
  });

  it('leaves a message that names no package', () => {
    expect(plan('something else', '{}')).toBeUndefined();
  });
});
