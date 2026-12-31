/**
 * The script of a stand-in engine. `body` answers one command, given as `args`, and runs once for
 * each command of a run of several.
 */
export function fakeEngineScript(body: string): string {
  return [
    `#!${process.execPath}`,
    "const { readFileSync, writeFileSync } = process.getBuiltinModule('node:fs');",
    `const answer = (args) => { const out = args[args.indexOf('--out') + 1]; ${body} };`,
    'const args = process.argv.slice(2);',
    "if (args[0] !== 'project-checks') { answer(args); } else {",
    '  const after = (flag) => args[args.indexOf(flag) + 1];',
    "  const steps = readFileSync(after('--steps'), 'utf8').trim().split('\\n');",
    '  for (const step of steps) { answer(JSON.parse(step)); }',
    "  writeFileSync(after('--out'), 'null\\n'.repeat(steps.length));",
    '}',
    '',
  ].join('\n');
}
