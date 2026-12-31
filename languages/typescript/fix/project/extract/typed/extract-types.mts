import type TypeScript from 'typescript';
import type { FactUnit } from '../../../../../../shared/rules/facts/typed/fact-types.mts';
import type {
  Candidate,
  Candidates,
  PartialCandidate,
} from '../../../../../../shared/fix/recipes/extract/typed/extract-types.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { FixContext, Planned, Project, ReplaceEdit } from '../../typed/project-types.mts';

export type { Candidate, PartialCandidate };

export type Side = 0 | 1;

export type Both<T> = readonly [T, T];

export type UnitNode = TypeScript.FunctionLikeDeclaration;

export type Region = { readonly pos: number; readonly end: number };

export type RunRegion = Region & { readonly start: number };

export type SymbolSet = Set<TypeScript.Symbol | undefined>;

type Occurrence = { readonly a: TypeScript.Node; readonly b: TypeScript.Node };

export type Hole = {
  readonly key: string;
  readonly kind: 'literal' | 'parameter' | 'thunk' | 'type';
  readonly occurrences: [Occurrence, ...Occurrence[]];
};

export type NamedHole = Hole & { readonly name: string };

export type InputPair = {
  readonly symbol: TypeScript.Symbol | undefined;
  readonly nodes: Both<TypeScript.Identifier>;
};

export type ExtractEnv = {
  readonly project: Project;
  readonly context: FixContext;
  readonly sourceFile: TypeScript.SourceFile;
  readonly path: string;
  readonly checker: TypeScript.TypeChecker;
  readonly claimed: ReadonlySet<string>;
  readonly claim: (name: string) => void;
};

export type SharedEnv = ExtractEnv & {
  readonly typeHoles: boolean;
  readonly units: Both<UnitNode>;
  readonly regions: Both<Region>;
  readonly written: Both<SymbolSet>;
  readonly regionWrites: Both<SymbolSet>;
};

export type AlignEnv = SharedEnv & {
  readonly forward: Map<TypeScript.Symbol | undefined, TypeScript.Symbol | undefined>;
  readonly backward: Map<TypeScript.Symbol | undefined, TypeScript.Symbol | undefined>;
  readonly holes: Map<string, Hole>;
  readonly inputs: Map<TypeScript.Symbol | undefined, InputPair>;
  readonly typeSites: Set<string>;
  readonly pending: Both<TypeScript.Node>[];
};

export type HoleEnv = Pick<
  AlignEnv,
  'checker' | 'sourceFile' | 'units' | 'regions' | 'written' | 'regionWrites'
> & { readonly holes: Map<string, Hole> };

export type TemplateEnv = {
  readonly checker: TypeScript.TypeChecker;
  readonly unit: TypeScript.Node;
  readonly holeNodes: readonly TypeScript.Node[];
};

export type Aligned =
  | { readonly declined: string; readonly holes?: undefined; readonly inputs?: undefined }
  | {
      readonly declined?: undefined;
      readonly holes: Hole[];
      readonly inputs: InputPair[];
      readonly typeSites: number;
    };

export function eachSide<T, R>(pair: Both<T>, visit: (item: T, side: Side) => R): Both<R> {
  return [visit(pair[0], 0), visit(pair[1], 1)];
}

export type LineSpan = { readonly start: number; readonly end: number };

export function lineSpanOf(run: unknown): LineSpan {
  const start = fieldOf(run, 'start');
  const end = fieldOf(run, 'end');
  if (typeof start !== 'number' || typeof end !== 'number') {
    throw new TypeError('A partial run of a near-duplicate finding has no line range');
  }
  return { start, end };
}

export type Found = {
  readonly matches: unknown;
  readonly notes: readonly string[];
  readonly units: readonly FactUnit[];
  readonly nodes: readonly UnitNode[];
};

export type Strategy<C extends Candidate, Input> = {
  readonly candidatesOf: (matches: unknown) => Candidates<C>;
  readonly inputOf: (candidate: C, found: Found) => Input;
  readonly extract: (input: Input, env: ExtractEnv) => Extracted;
};

export type Extracted = Planned<ReplaceEdit> & { readonly widened?: readonly ReplaceEdit[] };

export type WholeInput = {
  readonly units: Both<UnitNode>;
  readonly label: string;
  readonly engineHoles: number;
};

export type PartialInput = {
  readonly units: Both<UnitNode>;
  readonly runs: Both<LineSpan>;
  readonly label: string;
  readonly engineHoles: number;
};

export function paired<T>(left: readonly T[], right: readonly T[]): Both<T>[] {
  return left.flatMap((item, index) => {
    const other = right[index];
    return other === undefined ? [] : [[item, other] as const];
  });
}

export function bodyOf(unit: UnitNode): TypeScript.Node {
  return unit.body ?? unit;
}

export type Run = readonly [TypeScript.Statement, ...TypeScript.Statement[]];

export type RunSide = {
  readonly unit: UnitNode;
  readonly statements: Run;
  readonly region: RunRegion;
  readonly checker: TypeScript.TypeChecker;
  readonly written: SymbolSet;
  readonly regionWrites: SymbolSet;
};

export type RunOutput =
  | {
      readonly kind: 'value';
      readonly where: string;
      readonly name: string;
      readonly keyword: 'const' | 'let';
      readonly typeText: string | undefined;
    }
  | { readonly kind: 'return' | 'none'; readonly where?: undefined };

export function extractEnv(base: Omit<ExtractEnv, 'claimed' | 'claim'>): ExtractEnv {
  const claimed = new Set<string>();
  return {
    ...base,
    claimed,
    claim(name) {
      claimed.add(name);
    },
  };
}
