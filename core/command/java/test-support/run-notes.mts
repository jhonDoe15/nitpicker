function errorProneRunNote(files: number): string {
  return `Error Prone compiled all ${String(files)} files of main of the project: no engine.`;
}

export function errorProneRunNotes(plansErrorProne: boolean, files: number): unknown[] {
  return plansErrorProne
    ? [
        {
          tool: 'errorprone',
          snapshot: 'head',
          rule: 'run-note',
          path: '.',
          message: errorProneRunNote(files),
        },
      ]
    : [];
}

export function junitRunNotes(plansErrorProne: boolean): string {
  return plansErrorProne
    ? `  <system-out>Notes:\nerrorprone (head): ${errorProneRunNote(1)}</system-out>\n`
    : '';
}

export function sarifRunNotes(plansErrorProne: boolean): string {
  if (!plansErrorProne) {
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
