import type { ModelName, NamedTest } from '../../logic/typed/term-types.mts';

export type TreeNode = {
  readonly kind: string;
  readonly children: readonly TreeNode[];
  readonly value?: string | undefined;
  readonly text?: string;
  readonly item?: string;
  readonly binding?: string;
  readonly literal?: string;
  readonly start?: number;
  readonly end?: number;
  readonly commutes?: true | undefined;
  readonly unstable?: true;
  readonly addressTaken?: true;
  readonly bits?: number;
  readonly signed?: true;
  readonly model?: ModelName;
  readonly helper?: NamedTest;
  readonly operation?: string;
};

export type TreeFields = Omit<TreeNode, 'kind' | 'children'>;

export type BoundName = {
  readonly kind: 'name';
  readonly binding: 'bound';
  readonly value: string;
};

export type NearUnit = {
  readonly id: string;
  readonly file: string;
  readonly name: string;
  readonly final: boolean;
  readonly tree: TreeNode;
};

export type KeyMode = {
  readonly bound: 'number' | 'erase' | 'id';
  readonly values: boolean;
  readonly parameters?: ReadonlyMap<string, number> | undefined;
};
