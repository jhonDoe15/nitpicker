import type { FixContext, Project, ProjectEdit, ReplaceEdit } from '../typed/project-types.mts';
import { composed } from './text-edits.mts';
import { createProject } from '../model/project-model.mts';
import { projectGraph } from '../model/project-graph.mts';

import { addToGroup } from '../../../../../shared/lists/lists.mts';

type Move = { readonly from: string; readonly to: string };

type Overlay = {
  readonly texts: Map<string, string | undefined>;
  readonly moves: Map<string, string>;
};

function applyFileEdit(context: FixContext, edit: ProjectEdit, { texts, moves }: Overlay): void {
  if (edit.type === 'write' && 'text' in edit) {
    texts.set(edit.path, edit.text);
  } else if (edit.type === 'delete' && 'path' in edit) {
    texts.set(edit.path, undefined);
  } else if (edit.type === 'move' && 'from' in edit) {
    texts.set(edit.to, context.read(edit.from));
    texts.set(edit.from, undefined);
    moves.set(edit.to, edit.from);
  }
}

function overlayOf(
  context: FixContext,
  edits: readonly ProjectEdit[],
  moves: Map<string, string>,
): Map<string, string | undefined> {
  const texts = new Map<string, string | undefined>();
  const byPath = Map.groupBy(
    edits.filter((edit): edit is ReplaceEdit => edit.type === 'replace' && 'start' in edit),
    ({ path }) => path,
  );
  for (const [name, list] of byPath) {
    texts.set(name, composed(context.read(name) ?? '', list));
  }
  for (const edit of edits) {
    applyFileEdit(context, edit, { texts, moves });
  }
  return texts;
}

function errorCount(project: Project, name: string): number {
  if (!project.has(name)) {
    return 0;
  }
  const file = project.absolute(name);
  return (
    project.service.getSyntacticDiagnostics(file).length +
    project.service.getSemanticDiagnostics(file).length
  );
}

function importersIn(project: Project): Map<string, string[]> {
  const importers = new Map<string, string[]>();
  for (const { source, dependencies } of projectGraph(project).modules) {
    for (const { resolved } of dependencies) {
      addToGroup(importers, resolved, source);
    }
  }
  return importers;
}

function importersOfRemoved(project: Project, removed: readonly string[]): string[] {
  if (removed.length === 0) {
    return [];
  }
  const importers = importersIn(project);
  return removed.flatMap((name) => importers.get(name) ?? []);
}

function withImporters(project: Project, names: readonly string[]): string[] {
  const importers = importersIn(project);
  const covered = new Set(names);
  for (const name of covered) {
    for (const importer of importers.get(name) ?? []) {
      covered.add(importer);
    }
  }
  return [...covered];
}

export function verifyMove(
  context: FixContext,
  project: Project,
  { edits, renames }: { readonly edits: readonly ProjectEdit[]; readonly renames: readonly Move[] },
): string | undefined {
  const moves = new Map(renames.map(({ from, to }) => [to, from]));
  const texts = overlayOf(context, edits, moves);
  const written = [...texts].filter(([, text]) => text !== undefined).map(([name]) => name);
  const removed = [...texts].filter(([, text]) => text === undefined).map(([name]) => name);
  const after = createProject({
    projectRoot: context.projectRoot,
    files: [...context.files, ...written.map((name) => ({ path: name }))],
    read: (name) => (texts.has(name) ? texts.get(name) : context.read(name)),
    javascript: context.inputs?.layout?.javascript === true,
  });
  try {
    const worse = withImporters(after, [...written, ...importersOfRemoved(project, removed)]).find(
      (name) => errorCount(after, name) > errorCount(project, moves.get(name) ?? name),
    );
    return worse === undefined ? undefined : `the change would add errors to ${worse}`;
  } finally {
    after.dispose();
  }
}

export function verifyEdits(
  context: FixContext,
  project: Project,
  edits: readonly ProjectEdit[],
): string | undefined {
  return verifyMove(context, project, { edits, renames: [] });
}
