import { createHash } from 'node:crypto';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { RUN_SCRATCH_ENVIRONMENT } from '../../../../../shared/processes/run-projects/run-projects.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldsOf, listOf } from '../../../../../shared/values/readers.mts';

type Validate = (ruleSet: unknown) => unknown;

type Origin = { readonly validator: string; readonly environment?: Environment };

function written(_key: string, value: unknown): unknown {
  return value instanceof RegExp || typeof value === 'function' ? String(value) : value;
}

function withoutConfigFile(options: unknown): unknown {
  const { tsConfig, ...rest } = fieldsOf(options);
  return { ...rest, tsConfig: tsConfig !== undefined };
}

type Kept = { readonly folder: string; readonly validator: string };

function markerOf(part: unknown, { folder, validator }: Kept): string {
  const text = JSON.stringify([validator, part], written);
  return path.join(folder, `valid-rules-${createHash('sha256').update(text).digest('hex')}`);
}

function unchecked(ruleSet: unknown, kept: Kept) {
  const { forbidden, options, ...rest } = fieldsOf(ruleSet);
  const shared = markerOf({ ...rest, options: withoutConfigFile(options) }, kept);
  const rules = listOf(forbidden)
    .map((rule) => ({ rule, marker: markerOf(rule, kept) }))
    .filter(({ marker }) => !existsSync(marker));
  const markers = [shared, ...rules.map(({ marker }) => marker)];
  if (!existsSync(shared)) {
    return { part: ruleSet, markers };
  }
  const narrowed = { ...fieldsOf(ruleSet), forbidden: rules.map(({ rule }) => rule) };
  return { part: rules.length === 0 ? undefined : narrowed, markers };
}

export function withKeptValidation(
  validate: Validate,
  { validator, environment = process.env }: Origin,
): Validate {
  return (ruleSet) => {
    const folder = environment[RUN_SCRATCH_ENVIRONMENT];
    if (folder === undefined || !existsSync(folder)) {
      return validate(ruleSet);
    }
    const { part, markers } = unchecked(ruleSet, { folder, validator });
    if (part !== undefined) {
      validate(part);
      attempt(() => {
        for (const marker of markers) {
          writeFileSync(marker, '');
        }
      });
    }
    return ruleSet;
  };
}
