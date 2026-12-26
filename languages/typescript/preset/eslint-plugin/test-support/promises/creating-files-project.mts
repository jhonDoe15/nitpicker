import { rule } from '../../rules/lifecycles/memo/no-cached-rejection.mts';
import { typedIoProject } from '../projects/typed-io-project.mts';
import { inClass } from './kept-promise-cases.mts';

export type Case = {
  readonly title: string;
  readonly creates: string;
  readonly owner?: string;
  readonly inTest?: string;
  readonly built?: string;
};

const CLASS = inClass(
  'private readonly users',
  'users',
  'onLoad(listener: () => void) { listener(); }',
);
const DECLARED = `declare function run(value: unknown): Promise<string[]>;
declare function register(value: unknown): void;
declare function wrap<T>(value: T): { value: T; load(id: string): Promise<unknown> };
declare function limit<T>(work: () => T): T;
declare function createServer(handler: unknown): { listen(): Promise<void>; close(): void };
declare class Worker { constructor(work: unknown); close(): void }
declare class Service { constructor(loader: unknown); start(): Promise<void>; login(): Promise<void> }
declare class Socket { onmessage?: () => void; addEventListener(name: string, listener: () => void): void }
declare const app: { register(value: unknown): Promise<void> };
declare const ids: string[];
declare const host: { attach(value: unknown): Promise<void> };
declare function getOrCreate<T>(all: Map<string, T>, id: string, value: T): T;
type Row = { id: string; at: Date; sizes: Map<string, number>; next?: Row; pair: [string, number] };
declare function rowOf(value: unknown): Row;
declare function anythingOf(value: unknown): unknown;
declare function pageOf<T>(value: T): Promise<{ value: T }>;
declare const shared: { loader?: unknown };
declare const events: { on(name: string, listener: () => void): void };
`;

function creatingFile({ creates, owner = CLASS }: Case, index: number): string {
  const file = `./case-${String(index + 1)}`;
  const isImported = creates.includes('OWNER');
  const name = owner.includes('createLoader') ? 'createLoader' : 'Users';
  return `${isImported ? '' : `import { ${name} } from ${JSON.stringify(file)};\n`}${creates.replaceAll('OWNER', file)}`;
}

function creatingFiles(each: Case, index: number): [string, string][] {
  const name = `creating-${String(index + 1)}`;
  const { inTest, built } = each;
  return [
    [`${name}.ts`, creatingFile(each, index)],
    ...(inTest === undefined
      ? []
      : [[`${name}.test.ts`, creatingFile({ ...each, creates: inTest }, index)] as const]),
    ...(built === undefined ? [] : [[`dist/case-${String(index + 1)}.d.ts`, built] as const]),
  ].map(([file, content]) => [file, content]);
}

export function runCreatingFiles(
  name: string,
  silent: readonly Case[],
  reported: readonly Case[],
): void {
  const { tester, typed } = typedIoProject(
    name,
    DECLARED,
    Object.fromEntries([...silent, ...reported].flatMap(creatingFiles)),
  );
  tester.run(`no-cached-rejection by the files that create the owner: ${name}`, rule, {
    valid: silent.map(({ title, owner = CLASS }) => ({
      ...typed(owner),
      name: `${title} is short-lived`,
    })),
    invalid: reported.map(({ title, owner = CLASS }) => ({
      ...typed(owner),
      name: `${title} is lasting`,
      errors: [{ messageId: 'keptPerKey' }],
    })),
  });
}
