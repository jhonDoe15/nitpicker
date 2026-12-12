export type RunNotes = 'error-prone' | 'none';

const NO_NOTES: RunNotes = 'none';

function errorProneRunNote(files: number): string {
  return `Error Prone compiled all ${String(files)} files of main of the project: no engine.`;
}

export function errorProneRunNotes(notes: RunNotes, files: number): unknown[] {
  return notes === NO_NOTES
    ? []
    : [
        {
          tool: 'errorprone',
          snapshot: 'head',
          rule: 'run-note',
          path: '.',
          message: errorProneRunNote(files),
        },
      ];
}

export function junitRunNotes(notes: RunNotes): string {
  return notes === NO_NOTES
    ? ''
    : `  <system-out>Notes:\nerrorprone (head): ${errorProneRunNote(1)}</system-out>\n`;
}

export function sarifRunNotes(notes: RunNotes): string {
  if (notes === NO_NOTES) {
    return '[]';
  }
  const text = JSON.stringify(`errorprone (head): ${errorProneRunNote(1)}`);
  return [
    '[',
    '            {',
    '              "level": "note",',
    '              "message": {',
    `                "text": ${text}`,
    '              }',
    '            }',
    '          ]',
  ].join('\n');
}
