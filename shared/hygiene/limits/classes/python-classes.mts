import { leadingSpaces } from '../../../conventions/lines.mts';
import { makeFact } from '../scanning/facts.mts';
import { blankComments, lineAt } from '../scanning/scan.mts';
import { patternLength } from '../scanning/pattern-length.mts';
import type { Bounds, Fact } from '../fact-types.mts';
import { textOf } from '../../../values/readers.mts';

type Statement = { text: string; readonly line: number };
type ClassBody = {
  readonly name: string;
  readonly bases: string;
  readonly start: number;
  readonly bodyLines: readonly string[];
};

const CLASS = /^([ \t]*)class\s+(\w+)\s*(?:\(([^)]*)\)\s*)?:/gmu;
const TABLE = /^__tablename__\s*=\s*['"](\w+)['"]/u;
const DB_TABLE = /\bdb_table\s*=\s*['"](\w+)['"]/u;
const STATEMENT = /^(\w+)\s*[:=]/u;
const STRING_COLUMN = /\b(?:String|Unicode|CHAR|VARCHAR|NVARCHAR)\(\s*(?:length\s*=\s*)?(\d+)/u;
const ORM_COLUMN = /\b(?:Column|mapped_column)\(/u;
const DJANGO_COLUMN = /\b(?:Char|Email|Slug|URL)Field\(/u;
const INPUT_FIELD = /\b(?:serializers|forms)\.\w+Field\(/u;
const MAX_LENGTH = /\bmax_length\s*=\s*(\d+)/u;
const MIN_LENGTH = /\bmin_length\s*=\s*(\d+)/u;
const PATTERN = /\b(?:pattern|regex)\s*=\s*r?(["'])(.+?)\1/u;
const LE = /\ble\s*=\s*(\d+)/u;
const VALIDATOR_CALL = /\b(?:Field|constr|StringConstraints|conint)\(/u;

function numberFrom(pattern: RegExp, text: string): number | undefined {
  const found = pattern.exec(text)?.[1];
  return found === undefined ? undefined : Number(found);
}

function continueLast(statements: readonly Statement[], line: string): void {
  for (const last of statements.slice(-1)) {
    last.text += ` ${line.trim()}`;
  }
}

function bracketBalance(line: string): number {
  return (line.match(/[([{]/gu)?.length ?? 0) - (line.match(/[)\]}]/gu)?.length ?? 0);
}

function statementsOf(lines: readonly string[], startLine: number): Statement[] {
  const firstLine = lines.find((line) => line.trim() !== '');
  const indent = firstLine === undefined ? 0 : leadingSpaces(firstLine);
  const statements: Statement[] = [];
  let open = 0;
  for (const [offset, line] of lines.entries()) {
    if (open === 0 && line.trim() !== '' && leadingSpaces(line) === indent) {
      statements.push({ text: line.trim(), line: startLine + offset });
    } else if (open > 0) {
      continueLast(statements, line);
    }
    open = Math.max(open + bracketBalance(line), 0);
  }
  return statements;
}

function classBodies(text: string): ClassBody[] {
  const lines = text.split(/\r?\n/u);
  return [...text.matchAll(CLASS)].map((match) => {
    const start = lineAt(text, match.index);
    const after = lines.slice(start);
    const end = after.findIndex(
      (line) => line.trim() !== '' && leadingSpaces(line) <= textOf(match[1]).length,
    );
    return {
      name: textOf(match[2]),
      bases: match[3] ?? '',
      start,
      bodyLines: end === -1 ? after : after.slice(0, end),
    };
  });
}

function patternBounds(text: string): { readonly min?: number; readonly max?: number } {
  const regex = PATTERN.exec(text)?.[2];
  return regex === undefined ? {} : (patternLength(regex, { python: true }) ?? {});
}

export function pythonFacts(file: string, source: string): Fact[] {
  const text = blankComments(source, { hash: true });
  return classBodies(text)
    .flatMap((entity) => {
      const statements = statementsOf(entity.bodyLines, entity.start + 1);
      const table = statements
        .map(({ text: statement }) => TABLE.exec(statement)?.[1] ?? DB_TABLE.exec(statement)?.[1])
        .find((name) => name !== undefined);
      const isTable = entity.bases.includes('SQLModel') && /table\s*=\s*True/u.test(entity.bases);
      return statements.map((statement) => ({ ...statement, entity, table, isTable }));
    })
    .flatMap(({ text: statement, line, entity, table, isTable }) => {
      const field = STATEMENT.exec(statement)?.[1];
      if (field === undefined || field.startsWith('__')) {
        return [];
      }
      const names = {
        entityNames: [entity.name, table],
        fieldNames: [field],
        label: `${entity.name}.${field}`,
        file,
        line,
        style: 'python',
      };
      const orm = ORM_COLUMN.test(statement) ? numberFrom(STRING_COLUMN, statement) : undefined;
      const input = INPUT_FIELD.test(statement);
      const djangoColumn = DJANGO_COLUMN.test(statement) && !input;
      const django = djangoColumn ? numberFrom(MAX_LENGTH, statement) : undefined;
      const validated =
        input || django !== undefined || (VALIDATOR_CALL.test(statement) && !djangoColumn);
      const max = validated ? numberFrom(MAX_LENGTH, statement) : undefined;
      const bounds: Bounds = validated
        ? {
            max: Math.min(max ?? Infinity, patternBounds(statement).max ?? Infinity),
            min: numberFrom(MIN_LENGTH, statement) ?? patternBounds(statement).min,
            maximum: numberFrom(LE, statement),
          }
        : {};
      const width = orm ?? django ?? (isTable ? max : undefined);
      const stored = ORM_COLUMN.test(statement) || djangoColumn;
      return [
        ...(stored ? [makeFact({ ...names, kind: 'field' })] : []),
        ...(width === undefined ? [] : [makeFact({ ...names, kind: 'column', width })]),
        ...(validated ? [makeFact({ ...names, kind: 'validation', bounds: finite(bounds) })] : []),
      ];
    });
}

function finite(bounds: Bounds): Bounds {
  return {
    ...bounds,
    max: Number.isFinite(bounds.max) ? bounds.max : undefined,
    min: bounds.min !== undefined && bounds.min > 0 ? bounds.min : undefined,
  };
}
