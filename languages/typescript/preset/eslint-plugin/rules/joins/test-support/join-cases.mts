import { randomUUID } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import path from 'node:path';

export type JoinError = {
  messageId: string;
  data: { first: string; second: string };
  suggestions?: { messageId: string; output: string }[];
};
export type JoinCase = { filename: string; code: string };
export type JoinCaseWithErrors = JoinCase & { errors: JoinError[] };
type CaseSource = { header: string; body: string };

export function caseIn(projectRoot: string, source: CaseSource & { errors?: undefined }): JoinCase;
export function caseIn(
  projectRoot: string,
  source: CaseSource & { errors: JoinError[] },
): JoinCaseWithErrors;
export function caseIn(
  projectRoot: string,
  { header, body, errors }: CaseSource & { errors?: JoinError[] | undefined },
): JoinCase | JoinCaseWithErrors {
  const code = `${header}\nexport async function run() {\n${body}\n}\n`;
  const filename = path.join(projectRoot, `src/case-${randomUUID()}.ts`);
  writeFileSync(filename, code);
  return { filename, code, ...(errors === undefined ? {} : { errors }) };
}

export function crossed(messageId: string, first: string, second: string): JoinError[] {
  return [{ messageId, data: { first, second } }];
}
