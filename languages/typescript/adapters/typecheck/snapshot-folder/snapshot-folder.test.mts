import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { realTemporaryDirectory } from '../../../../../core/tooling/temporary-files.mts';
import { normalizeTypeScriptDiagnostics } from '../../static-checks/typescript.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { withoutSnapshotFolder } from './snapshot-folder.mts';

const ts = typescriptApi();
const roots = new Set<string>();

afterAll(() => {
  for (const root of roots) {
    rmSync(root, { recursive: true, force: true });
  }
});

function worktreeAt(folder: 'head' | 'base' = 'head'): { root: string; projectRoot: string } {
  const root = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-diff-'));
  roots.add(root);
  const projectRoot = path.join(root, folder, 'packages', 'vue-query');
  mkdirSync(projectRoot, { recursive: true });
  return { root, projectRoot };
}

function messageNaming(sibling: string): string {
  const expected = `'import("src/queryClient").QueryClient'`;
  const actual = `'import("${sibling}/src/queryClient").QueryClient'`;
  return `Argument of type ${expected} is not assignable to parameter of type ${actual}.`;
}

function siblingMessage(folder: string): string {
  return messageNaming(`${folder}/packages/query-core`);
}

const RELATIVE_MESSAGE = messageNaming('../query-core');

function diagnosticWith(messageText: string): TypeScript.Diagnostic {
  return {
    file: undefined,
    start: undefined,
    length: undefined,
    category: ts.DiagnosticCategory.Error,
    code: 2379,
    messageText,
  };
}

describe('a path in the head or base folder of a quality-diff worktree', () => {
  it('reads as the path relative to the project root', () => {
    const { root, projectRoot } = worktreeAt();
    expect(withoutSnapshotFolder(siblingMessage(path.join(root, 'head')), projectRoot)).toBe(
      RELATIVE_MESSAGE,
    );
  });

  it('reads as a dot when the project is the whole head folder', () => {
    const { root } = worktreeAt();
    const projectRoot = path.join(root, 'head');
    const message = `Cannot write into '${projectRoot}' or '${projectRoot}/src/a.ts'.`;
    expect(withoutSnapshotFolder(message, projectRoot)).toBe(
      `Cannot write into '.' or 'src/a.ts'.`,
    );
  });

  it('reads the same in the base folder', () => {
    const { root, projectRoot } = worktreeAt('base');
    expect(withoutSnapshotFolder(siblingMessage(path.join(root, 'base')), projectRoot)).toBe(
      RELATIVE_MESSAGE,
    );
  });

  it('reads the same in two temporary worktrees', () => {
    const first = worktreeAt();
    const second = worktreeAt();
    expect(
      withoutSnapshotFolder(siblingMessage(path.join(first.root, 'head')), first.projectRoot),
    ).toBe(
      withoutSnapshotFolder(siblingMessage(path.join(second.root, 'head')), second.projectRoot),
    );
  });

  it('leaves a folder whose name only starts with the same text alone', () => {
    const { root, projectRoot } = worktreeAt();
    const sibling = `'${path.join(root, 'head')}-old/src/a.ts'`;
    expect(withoutSnapshotFolder(sibling, projectRoot)).toBe(sibling);
  });

  it('leaves messages alone when the project is in a folder that is neither head nor base', () => {
    const root = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-diff-'));
    roots.add(root);
    const projectRoot = path.join(root, 'other', 'packages', 'vue-query');
    const message = siblingMessage(path.join(root, 'other'));
    expect(withoutSnapshotFolder(message, projectRoot)).toBe(message);
  });

  it('leaves messages alone outside a quality-diff worktree', () => {
    const project = mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-project-'));
    roots.add(project);
    const message = siblingMessage(path.join(project, 'packages', 'query-core'));
    expect(withoutSnapshotFolder(message, project)).toBe(message);
  });
});

describe('the finding identity of a diagnostic that names a sibling path', () => {
  it('is the same in two temporary worktrees of the same commit', () => {
    const findings = [worktreeAt(), worktreeAt()].map(({ root, projectRoot }) =>
      normalizeTypeScriptDiagnostics({
        ts,
        diagnostics: [diagnosticWith(siblingMessage(path.join(root, 'head')))],
        projectRoot,
        analyzerName: 'typescript-typecheck',
        configRelativePath: 'tsconfig.json',
      }),
    );
    expect(findings[0]?.[0]?.message).toBe(RELATIVE_MESSAGE);
    expect(findings[0]?.[0]?.identity).toMatch(
      /^diagnostic:2379\|message:[0-9a-f]{24}\|symbol:\|occurrence:1$/u,
    );
    expect(findings[1]?.[0]?.identity).toBe(findings[0]?.[0]?.identity);
  });
});
