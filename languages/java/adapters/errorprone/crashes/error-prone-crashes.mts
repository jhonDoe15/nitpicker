import type { Fields } from '../../../../../shared/values/readers.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { nextColumn, positionIn } from '../../../builds/errorprone/engine-diagnostics.mts';
import { projectRelative, toolError } from './error-prone-places.mts';
import type { JavaFinding } from '../../typed/java-values.mts';

type CrashedCheck = {
  readonly check: string;
  readonly crashed: readonly unknown[];
  readonly roots: readonly string[];
  readonly enumsReported: boolean;
};

const CRASH_FIELD = 'crash';
const CAUSE_FIELD = 'cause';

function isCrash(diagnostic: unknown): boolean {
  return typeof fieldOf(diagnostic, CRASH_FIELD) === 'string';
}

export function splitCrashes(
  diagnostics: unknown,
  readSource: (file: unknown) => string,
): { diagnostics: unknown; crashes: unknown[]; enumsReported: boolean } {
  if (!Array.isArray(diagnostics)) {
    return { diagnostics, crashes: [], enumsReported: false };
  }
  const all = listOf(diagnostics);
  const crashes = all.filter((diagnostic) => isCrash(diagnostic));
  const recovered = crashes.flatMap((crash) => crashedEnumName(crash, readSource));
  return {
    diagnostics: [...all.filter((diagnostic) => !isCrash(diagnostic)), ...recovered],
    crashes,
    enumsReported: recovered.length > 0,
  };
}

const IDENTIFIER_NAME = 'IdentifierName';
const KNOWN_CRASHES = new Map([
  [
    'UnnecessarilyFullyQualified',
    /JCIdent cannot be cast to (?:class )?com\.sun\.source\.tree\.MemberSelectTree/u,
  ],
  [IDENTIFIER_NAME, /SourcePositionException: invalid source position/u],
]);
const ENUM_DECLARATION = /\benum\s+[\p{L}_$][\p{L}\p{N}_$]*/u;

function isKnownCrash(check: string, cause: unknown): boolean {
  return typeof cause === 'string' && KNOWN_CRASHES.get(check)?.test(cause) === true;
}

function crashedEnumName(crash: unknown, readSource: (file: unknown) => string): Fields[] {
  const check = textOf(fieldOf(crash, CRASH_FIELD));
  if (check !== IDENTIFIER_NAME || !isKnownCrash(check, fieldOf(crash, CAUSE_FIELD))) {
    return [];
  }
  const file = textOf(fieldOf(crash, 'file'));
  const text = readSource(file);
  const lines = text.split('\n').slice(0, Number(fieldOf(crash, 'line')));
  const index = lines.findLastIndex((line) => ENUM_DECLARATION.test(line));
  if (index === -1) {
    return [];
  }
  const before = textOf(lines[index]).slice(0, textOf(lines[index]).search(ENUM_DECLARATION));
  const column = before.split('').reduce(nextColumn, 1);
  return [
    {
      file,
      line: index + 1,
      endLine: index + 1,
      column,
      position: positionIn(text, index + 1, column),
      kind: 'WARNING',
      message: `[${IDENTIFIER_NAME}] Classes should be named in UpperCamelCase`,
      classAnnotations: [],
    },
  ];
}

export function crashNotes(
  crashes: readonly unknown[],
  roots: readonly string[],
  enumsReported: boolean,
): JavaFinding[] {
  const byCheck = Map.groupBy(crashes, (crash) => textOf(fieldOf(crash, CRASH_FIELD)));
  return [...byCheck].map(([check, crashed]) =>
    crashError({ check, crashed, roots, enumsReported }),
  );
}

function crashError({ check, crashed, roots, enumsReported }: CrashedCheck): JavaFinding {
  const places = crashed.map((crash) => {
    const file = textOf(fieldOf(crash, 'file'));
    const [relative = file] = projectRelative(file, roots);
    return `${relative}:${textOf(fieldOf(crash, 'line'))}`;
  });
  const cause = fieldOf(crashed[0], CAUSE_FIELD);
  const why = typeof cause === 'string' && cause !== '' ? ` (${cause})` : '';
  const known = crashed.every((crash) => isKnownCrash(check, fieldOf(crash, CAUSE_FIELD)));
  const files = places.length === 1 ? 'that file' : 'those files';
  const reported =
    enumsReported && check === IDENTIFIER_NAME ? " nitpicker reports the enum's name itself." : '';
  const consequence = known
    ? `, a known Error Prone bug, so it did not check ${files} and only its findings there are missing.` +
      `${reported} The crash is not a problem in this code.`
    : `, so it did not check ${files}; its findings in the other files and the findings of the other ` +
      'checks are kept. The crash is an Error Prone bug, not a problem in this code.';
  return {
    ...toolError(
      'check-crashed',
      `Error Prone's ${check} check crashed on ${places.join(', ')}${why}${consequence}`,
    ),
    identity: `check-crashed:${check}`,
    ...(known ? { classification: 'descriptive' } : {}),
  };
}
