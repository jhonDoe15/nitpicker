import type {
  ConfigEntry,
  ProfiledDocument,
} from '../../../../adapters/spring/typed/config-types.mts';
import type { FileKind, LineTable } from '../locate/locate-types.mts';

export type ConfigTarget = {
  readonly document: ProfiledDocument;
  readonly entry: ConfigEntry | undefined;
  readonly rule: string;
  readonly path: string;
  readonly documents: readonly ProfiledDocument[];
};

type Plain = { readonly skip?: undefined };

export type Operation =
  | (Plain & { readonly kind: 'insert' | 'remove' | 'narrow' })
  | (Plain & { readonly kind: 'value'; readonly to: (old: string) => string })
  | (Plain & { readonly kind: 'rename'; readonly from: string; readonly to: string })
  | { readonly kind?: undefined; readonly skip: string };

export type ConfigItem = { readonly target: ConfigTarget; readonly op: Operation };

export type ConfigFile = {
  readonly path: string;
  readonly text: string;
  readonly kind: FileKind;
  readonly table: LineTable;
};
