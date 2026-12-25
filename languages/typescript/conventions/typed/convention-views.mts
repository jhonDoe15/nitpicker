import type * as Prettier from 'prettier';
import type { ChoiceConvention } from '../../../../shared/values/config-types.mts';
import { layeredPrettierOptions as untypedLayeredPrettierOptions } from '../../adapters/prettier/prettier-layers.mts';
import { fileNameComplies as untypedFileNameComplies } from '../file-name-casing.mts';
import {
  prettierConventionOptions as untypedPrettierConventionOptions,
  PRETTIER_CONVENTIONS as UNTYPED_PRETTIER_CONVENTIONS,
} from '../prettier-conventions.mts';
import type { Convention } from '../../../../shared/conventions/convention-types.mts';

export const layeredPrettierOptions: (
  prettier: typeof Prettier,
  settings: {
    readonly precedence: readonly string[];
    readonly policyOptions: Prettier.Options;
    readonly liveProjectRoot: string;
    readonly relativePath: string;
  },
) => Promise<Prettier.Options> = untypedLayeredPrettierOptions;

export const fileNameComplies: (file: string, casing: string, text: string | undefined) => boolean =
  untypedFileNameComplies;

export const prettierConventionOptions: (
  conventions: Readonly<Record<string, string>>,
) => Prettier.Options = untypedPrettierConventionOptions;

export const PRETTIER_CONVENTIONS: readonly (Convention & ChoiceConvention)[] =
  UNTYPED_PRETTIER_CONVENTIONS;
