import type { Convention } from '../../../../shared/conventions/convention-types.mts';
import type { ChoiceConvention } from '../../../../shared/values/config-types.mts';

export type ChosenOptions = Readonly<Record<string, unknown>>;

export type Chooser = (id: string, mapping: (value: string) => ChosenOptions) => ChosenOptions;

type Measure = (text: string, file: string, evidence?: readonly string[]) => string | undefined;

export type ChoiceDefinition = ChoiceConvention & {
  readonly fallback: string;
  readonly measure: Measure;
  readonly evidence?: NonNullable<Convention['evidence']>;
};

export type ChoiceInput = Omit<ChoiceDefinition, 'options' | 'files' | 'optionLabels'> & {
  readonly optionLabels: Readonly<Record<string, string>>;
};
