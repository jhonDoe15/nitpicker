import { readFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import type { Finding } from '../../../adapters/static-checks/shared.mts';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { readHeadPolicy, readLayout } from '../../head-policy.mts';
import { type ClassMeasure, measureClasses } from './class-measures.mts';
import { type FileFacts, fileFacts, resolveBase } from './class-links.mts';
import { containedPath } from '../../../../../core/fix/tool-steps/paths/contained-path.mts';
import {
  classLimitFindings,
  inheritanceDepth,
} from '../../../../../shared/rules/size/class-limits.mts';

const ts = typescriptApi();

const TRIVIA = String.raw`(?:[\s\x85\u200B]|\/\*(?:[^*]|\*(?!\/))*\*\/|\/\/.*$)*`;
const CLASS_HEAD = new RegExp(
  String.raw`\bclass\b${TRIVIA}(?:[\p{ID_Continue}$\u200C\u200D]+${TRIVIA})?(?:[\{<\\]|extends|implements)`,
  'mu',
);

function parse(source: string, text: string): TypeScript.SourceFile {
  return ts.createSourceFile(source, text, ts.ScriptTarget.Latest, true);
}

function classesIn(source: string, file: string): ClassMeasure[] {
  const text = readFileSync(source, 'utf8');
  return CLASS_HEAD.test(text) ? measureClasses(parse(source, text), [file, source]) : [];
}

function factsReader(
  measures: ReadonlyMap<string, readonly ClassMeasure[]>,
): (source: string) => FileFacts | undefined {
  const known = new Map<string, FileFacts>();
  return (source) => {
    const classes = measures.get(source);
    const cached = known.get(source);
    if (classes === undefined || cached !== undefined) {
      return cached;
    }
    const facts = fileFacts(parse(source, readFileSync(source, 'utf8')), classes);
    known.set(source, facts);
    return facts;
  };
}

export function typescriptClassLimitFindings(
  projectRoot: string,
  analyzerName: string,
  environment: NodeJS.ProcessEnv,
): Finding[] {
  const layout = readLayout(environment);
  const policy = readHeadPolicy(environment);
  const measures = new Map(
    layout
      .projectCodeFiles(projectRoot)
      .filter((file) => layout.isSourceFile(file))
      .map((file) => {
        const source = containedPath(projectRoot, file);
        return [source, classesIn(source, file)];
      }),
  );
  const factsOf = factsReader(measures);
  const measured = [...measures.values()].flat().map((entry) => ({
    ...entry,
    inheritanceDepth: inheritanceDepth(entry, (child) => resolveBase(child, factsOf)),
  }));
  return classLimitFindings(measured, {
    analyzerName,
    thresholds: policy.thresholds,
    exceptions: policy.exceptions,
  });
}
