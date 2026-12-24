import { readFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import type { Finding } from '../../../adapters/static-checks/shared.mts';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { readHeadPolicy, readLayout } from '../typed/rule-views.mts';
import { measureClasses } from './class-measures.mts';
import { fileFacts, resolveBase } from './class-links.mts';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import {
  classLimitFindings,
  inheritanceDepth,
} from '../../../../../shared/rules/size/class-limits.mts';

const ts = typescriptApi();

function parse(projectRoot: string, file: string): TypeScript.SourceFile {
  const absolute = containedPath(projectRoot, file);
  return ts.createSourceFile(
    absolute,
    readFileSync(absolute, 'utf8'),
    ts.ScriptTarget.Latest,
    true,
  );
}

export function typescriptClassLimitFindings(
  projectRoot: string,
  analyzerName: string,
  environment: NodeJS.ProcessEnv,
): Finding[] {
  const layout = readLayout(environment);
  const policy = readHeadPolicy(environment);
  const parsed = layout
    .projectCodeFiles(projectRoot)
    .filter((file) => layout.isSourceFile(file))
    .map((file) => ({ file, sourceFile: parse(projectRoot, file) }))
    .map(({ file, sourceFile }) => ({
      sourceFile,
      source: containedPath(projectRoot, file),
      classes: measureClasses(sourceFile, [file, containedPath(projectRoot, file)]),
    }));
  const facts = new Map(
    parsed.map(({ source, sourceFile, classes }) => [source, fileFacts(sourceFile, classes)]),
  );
  const measured = parsed
    .flatMap(({ classes }) => classes)
    .map((entry) => ({
      ...entry,
      inheritanceDepth: inheritanceDepth(entry, (child) => resolveBase(child, facts)),
    }));
  return classLimitFindings(measured, {
    analyzerName,
    thresholds: policy.thresholds,
    exceptions: policy.exceptions,
  });
}
