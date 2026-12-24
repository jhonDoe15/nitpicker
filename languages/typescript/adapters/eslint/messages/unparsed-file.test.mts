import { describe, expect, it } from 'vitest';
import { unparsedNotes } from './unparsed-file.mts';

const PLACE = { context: 'src/a.ts', relativePath: 'src/a.ts', analyzerName: 'eslint-lint' };

describe('the note about a file that could not be parsed', () => {
  it('says that parsing failed when the parser gave no message', () => {
    const [note] = unparsedNotes({ ...PLACE, messages: [{ fatal: true }] });

    expect(note?.finding.message).toBe(
      'eslint-lint could not parse src/a.ts (parse failed), so it did not lint this file; ' +
        'the other files were linted.',
    );
    expect(note?.finding.location).toEqual({ line: 1, column: 1 });
  });

  it('gives the reason and the place that the parser reported', () => {
    const message = { fatal: true, message: 'Unexpected token', line: 3, column: 7 };

    const [note] = unparsedNotes({ ...PLACE, messages: [message] });

    expect(note?.finding.message).toBe(
      'eslint-lint could not parse src/a.ts (Unexpected token), so it did not lint this file; ' +
        'the other files were linted.',
    );
    expect(note?.finding.location).toEqual({ line: 3, column: 7 });
  });
});
