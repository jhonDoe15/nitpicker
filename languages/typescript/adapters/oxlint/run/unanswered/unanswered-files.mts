import {
  type EngineFinding,
  isOutsideProject,
  isParseFailure,
  isWithoutTypes,
} from '../../../../../../shared/engine/engine-rows.mts';
import type { NoticeStep } from '../../../../../../shared/engine/notices/engine-notices.mts';
import { noteEngineFailure } from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { LintResult } from '../../plan/oxlint-shapes.mts';
import type { AnsweredOutside } from '../outside-project/outside-project.mts';
import { LINT_STEP } from '../typed-sessions/lint-step.mts';

type Answered = {
  readonly refused: ReadonlyMap<string, string>;
  readonly outside: AnsweredOutside;
  readonly typedFiles: ReadonlySet<string>;
};

const LISTED_FILES = 20;
const OWN_RULES = "Nitpicker's own lint rules";

const UNREAD_ADVICE =
  'Rewrite what the engine cannot read as standard JavaScript or TypeScript, or exclude the files.';

const UNREAD_STEP: NoticeStep = {
  ...LINT_STEP,
  step: `${LINT_STEP.step}-unread-files`,
  unchecked: OWN_RULES,
  advice: UNREAD_ADVICE,
};

const REFUSED_STEP: NoticeStep = { ...UNREAD_STEP, step: `${LINT_STEP.step}-refused-files` };

const UNTYPED_STEP: NoticeStep = {
  ...LINT_STEP,
  step: `${LINT_STEP.step}-untyped-files`,
  unchecked: `${OWN_RULES} that need types`,
};

const COMPILER_STEP: NoticeStep = {
  ...LINT_STEP,
  step: `${LINT_STEP.step}-compiler`,
  unchecked: `${OWN_RULES} that need types`,
  advice:
    'Install the optional packages of nitpicker for this platform, or correct "tools.typescript.compiler" ' +
    'or TSRS_BINARY.',
};

function reasonsOf(findings: readonly EngineFinding[]): Map<string, string> {
  return new Map(findings.map(({ file, message }) => [file, message]));
}

function noteFiles(step: NoticeStep, problem: string, reasons: ReadonlyMap<string, string>): void {
  if (reasons.size === 0) {
    return;
  }
  const listed = [...reasons]
    .slice(0, LISTED_FILES)
    .map(([file, reason]) => `${file} (${reason})`)
    .join(', ');
  const rest = reasons.size - LISTED_FILES;
  noteEngineFailure(step, `${problem} ${listed}${rest > 0 ? ` and ${String(rest)} more` : ''}`);
}

/**
 * Fails the run when the engine left files without an answer that no other tool gives: a file it cannot read though
 * the typescript-eslint parser can, or one it has no types for though the project does.
 */
export function noteUnansweredFiles(
  findings: readonly EngineFinding[],
  { refused, outside, typedFiles }: Answered,
): void {
  const open = findings.filter(({ file }) => !refused.has(file));
  const untyped = open.filter(
    (finding) =>
      isWithoutTypes(finding) &&
      typedFiles.has(finding.file) &&
      !(isOutsideProject(finding) && outside(finding.file)),
  );
  noteFiles(UNREAD_STEP, 'the engine cannot read', reasonsOf(open.filter(isParseFailure)));
  noteFiles(UNTYPED_STEP, 'the engine has no types for', reasonsOf(untyped));
}

/** Fails the run for each file that the engine refused and that the linter read without an error of its own. */
export function noteRefusedFiles(
  refused: ReadonlyMap<string, string>,
  results: readonly LintResult[],
): void {
  const reported = new Set(
    results
      .filter(({ messages }) => messages.some(({ fatal }) => fatal === true))
      .map(({ filePath }) => filePath),
  );
  const silent = [...refused].filter(([file]) => !reported.has(file));
  noteFiles(REFUSED_STEP, 'the engine cannot read', new Map(silent));
}

export function noteMissingCompiler(): void {
  noteEngineFailure(COMPILER_STEP, 'no TypeScript 7 compiler is installed or starts');
}
