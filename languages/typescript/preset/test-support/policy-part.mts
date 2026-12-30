import type { Linter } from 'eslint';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { policyEntries } from '../eslint-config/shipped/policy-entries.mts';

type Project = {
  /** The project's `package.json`. */
  readonly manifest?: object;
  /** What the project sets in its policy. */
  readonly policy?: object;
  /** Its other files, by path. */
  readonly files?: Readonly<Record<string, string>>;
  /** What the parser gets for the entries that need types; without it they are parsed without. */
  readonly parserOptions?: Linter.ParserOptions;
};

function withParserOptions(entry: Linter.Config, parserOptions: Linter.ParserOptions = {}) {
  return entry.languageOptions?.parserOptions === undefined
    ? entry
    : { ...entry, languageOptions: { ...entry.languageOptions, parserOptions } };
}

/** All entries of nitpicker's lint policy for a project. */
export async function wholePolicy(project: Project = {}): Promise<Linter.Config[]> {
  const { manifest = {}, policy = {}, files = {}, parserOptions } = project;
  const root = await mkdtemp(path.join(tmpdir(), 'nitpicker-policy-part-'));
  try {
    const written = { 'package.json': manifest, 'policy.json': policy };
    const texts = Object.entries(written).map(([file, value]) => [file, JSON.stringify(value)]);
    writeFiles(root, { ...Object.fromEntries(texts), ...files });
    const environment = { ...process.env, [HEAD_POLICY_ENV]: path.join(root, 'policy.json') };
    const entries = await policyEntries(root, { environment, folder: root });
    return entries.map((entry) => withParserOptions(entry, parserOptions));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
}

/**
 * The entries of some parts of nitpicker's lint policy for a project, such as `syntax` for those that `policy.json`
 * names `nitpicker/syntax`, after the entry that gives every file its parser.
 */
export async function policyPart(
  parts: readonly string[],
  project: Project = {},
): Promise<Linter.Config[]> {
  const [parser, ...entries] = await wholePolicy(project);
  const wanted = new Set(parts.map((part) => `nitpicker/${part}`));
  const kept = entries.filter(({ name }) => name !== undefined && wanted.has(name));
  return parser === undefined ? kept : [parser, ...kept];
}
