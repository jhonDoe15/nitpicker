import { DEFAULT_PRESET, loadLanguages } from '../languages/language-table.mts';
import { runCli } from '../cli.mts';
import { PACKAGE_ROOT } from '../tooling/tool-resolution.mts';
import { captureOutput } from '../diff/reporting/test-support/output-capture.mts';
import { docsRef, LATEST_RELEASE_TAG } from '../../shared/messages/docs-url.mts';
import { indexEntries, readReferenceEntries, referenceUrl } from '../../shared/reference/store.mts';
import type { EntryIndex } from '../../shared/reference/typed/entry-types.mts';
import { fieldAt } from '../../scripts/json/fields.mts';
import { textOf } from '../../shared/values/readers.mts';
import { usageText } from '../help/usage-text.mts';
import { projectAnalyzers } from '../command/information/project-analyzers.mts';

export function installedLinks(manifest: unknown): InstalledLinks {
  const repositoryUrl = textOf(fieldAt(manifest, 'repository', 'url'))
    .replace(/^git\+/u, '')
    .replace(/\.git$/u, '');
  return {
    repositoryUrl,
    tagRoot: `${repositoryUrl}/blob/${docsRef({ version: textOf(fieldAt(manifest, 'version')), checkout: false })}`,
    reference: indexEntries(readReferenceEntries()),
  };
}

export function installedHelpUri(links: InstalledLinks, id: string): string | undefined {
  const entry = links.reference.exact.get(id)?.[0];
  return entry === undefined ? undefined : referenceUrl(entry, links.tagRoot);
}

export type InstalledLinks = {
  readonly repositoryUrl: string;
  readonly tagRoot: string;
  readonly reference: EntryIndex;
};

const EXAMPLE_PATH = 'src/main/example.ts';
const ENFORCEABLE = 'enforceable';
const EXAMPLE_FUNCTION = { name: 'example', startLine: 1, endLine: 4 };
const PRETTIER_MESSAGE =
  'These lines are not formatted with Prettier. Run `nitpicker --fix` to format the changed files; it skips a file that was already unformatted on the base, so format such lines by hand.';
const DEBUGGER_MESSAGE =
  '`debugger` statement is not allowed. If this is intended, add {"rule":"no-debugger",' +
  '"paths":["src/main/example.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.';
export function expectedDirtyFindings(links: InstalledLinks): object[] {
  return [
    {
      tool: 'eslint-lint',
      rule: 'no-debugger',
      path: EXAMPLE_PATH,
      identity:
        'message:`debugger` statement is not allowed|node:LastStatement|syntax:3e60f1dc2469d9ea675d7a1c|occurrence:1',
      message: DEBUGGER_MESSAGE,
      classification: ENFORCEABLE,
      enclosingFunction: EXAMPLE_FUNCTION,
      symbol: 'example',
      location: { line: 2, column: 3 },
      helpUri: installedHelpUri(links, 'eslint-lint/no-debugger'),
      anchor: { key: 'count:`debugger` statement is not allowed:text:3d3cda36d748dcd4e7c34fd3' },
      ratchet: {
        key: 'count:`debugger` statement is not allowed',
        value: 1,
        existingCodeOnly: true,
      },
      exception: { rule: 'no-debugger', paths: [EXAMPLE_PATH], reason: '...' },
      exceptionList: 'exceptions',
    },
    {
      tool: 'prettier-format',
      rule: 'prettier/prettier',
      path: EXAMPLE_PATH,
      identity: 'format-diff:3021261b8c9abc3d63b74d13',
      message: PRETTIER_MESSAGE,
      classification: ENFORCEABLE,
      enclosingFunction: EXAMPLE_FUNCTION,
      location: { line: 1, endLine: 1 },
      helpUri: installedHelpUri(links, 'prettier-format/prettier/prettier'),
    },
    {
      tool: 'prettier-format',
      rule: 'prettier/prettier',
      path: EXAMPLE_PATH,
      identity: 'format-diff:92772ea69de4f061a708c457',
      message: PRETTIER_MESSAGE,
      classification: ENFORCEABLE,
      enclosingFunction: EXAMPLE_FUNCTION,
      location: { line: 3, endLine: 3 },
      helpUri: installedHelpUri(links, 'prettier-format/prettier/prettier'),
    },
  ];
}
export function expectedSnapshotOutput(): string {
  return [
    "Following this project's conventions:",
    '  Trailing commas: none (used by 1 of 1 measured files)',
    '',
    'Quality snapshot summary',
    '✖ 2 enforceable findings',
    '  src/main/example.ts',
    '    example (lines 1-4)',
    '      Style:',
    `        lines 1, 3: ${PRETTIER_MESSAGE} [prettier-format/prettier/prettier]`,
    'By analyzer:',
    '  prettier-format: 2 enforceable, 0 descriptive',
    'Ran only: prettier-format. Run nitpicker without --analyzer before you finish.',
    'Full diagnostics: reports/snapshot/report.txt',
    'nitpicker: head: running 1 analyzer',
    '',
  ].join('\n');
}

export function expectedDirtyOutput(): string {
  return `Base: main (argument)

Quality gate summary
✖ 3 new enforceable violations
  by area: format 2 · lint 1
  by label: bug 1 · style 2 (focus with --label <label>)
  src/main/example.ts
    example (lines 1-4)
      line 2: ${DEBUGGER_MESSAGE.replace(/ If.*$/su, '')} [eslint-lint/no-debugger]
      Style:
        lines 1, 3: ${PRETTIER_MESSAGE} [prettier-format/prettier/prettier]
  If a finding is right as it is, the full diagnostics hold the exception to add, after "If this is intended".
Ran only: eslint-lint, prettier-format. Run nitpicker without --analyzer before you finish.
Full diagnostics: reports/dirty/report.txt
nitpicker: base 2 analyzers cached (node_modules/.cache/nitpicker; use --no-cache to rerun)
nitpicker: head: running 2 analyzers
`;
}

export async function checkoutOutput(
  links: InstalledLinks,
  args: readonly string[],
): Promise<string> {
  const output = captureOutput();
  await runCli({
    arguments_: args,
    currentProjectRoot: PACKAGE_ROOT,
    environment: {},
    stdout: output.stdout,
    stderr: output.stderr,
  });
  return `${output.stdoutText}${output.stderrText}`
    .replaceAll(`${links.repositoryUrl}/blob/main/`, () => `${links.tagRoot}/`)
    .replaceAll(`${links.repositoryUrl}/blob/${LATEST_RELEASE_TAG}/`, () => `${links.tagRoot}/`);
}

export async function installedHelpText(
  links: InstalledLinks,
  projectRoot: string,
): Promise<string> {
  await loadLanguages([DEFAULT_PRESET]);
  return usageText({
    analyzers: projectAnalyzers({ options: {}, environment: {}, currentProjectRoot: projectRoot }),
    referenceUrl: `${links.tagRoot}/docs/usage.md`,
  });
}
