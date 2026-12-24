import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { textOf } from '../../../shared/values/readers.mts';

export type OwnRuleRow = { readonly reports: string; readonly allowed: string };

const GUIDE = fileURLToPath(new URL('../../../docs/go-preset.md', import.meta.url));
const SECTION = /^## Own rules$(?<body>[\s\S]+?)^## /mu;
const ROW = /^\| `(?<rule>[a-z0-9-]+)` +\|(?<cells>.*)\|$/u;
const CELL_END = /(?<!\\)\|/u;

function cellText(cell: string | undefined): string {
  return (cell ?? '').replaceAll('\\|', '|').trim();
}

export function ownRuleTable(guide: string = readFileSync(GUIDE, 'utf8')): Map<string, OwnRuleRow> {
  const body = SECTION.exec(guide)?.groups?.['body'] ?? '';
  return new Map(
    body.split(/\r?\n/u).flatMap((line): [string, OwnRuleRow][] => {
      const found = ROW.exec(line)?.groups;
      if (found === undefined) {
        return [];
      }
      const [reports, allowed] = textOf(found['cells']).split(CELL_END);
      return [[textOf(found['rule']), { reports: cellText(reports), allowed: cellText(allowed) }]];
    }),
  );
}
