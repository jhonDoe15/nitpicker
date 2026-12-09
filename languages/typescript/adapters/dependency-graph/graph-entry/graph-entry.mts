import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { styleText } from 'node:util';
import { fieldOf, listOf, optionalText, textOf } from '../../../../../shared/values/readers.mts';
import { seedTreesFrom } from '../../../../../shared/project-files/seeded/seeded-trees.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { type GraphRequest, cliSettings, property } from './cli-steps.mts';
import { cruiseGraph } from './cruise-steps.mts';
import { cruiserAt } from './cruiser-source.mts';

const STDOUT_DESCRIPTOR = 1;
const STDERR_DESCRIPTOR = 2;

function parsedRequest(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    throw new Error('The import graph request is not valid JSON', { cause: error });
  }
}

function requestOf(file: string): GraphRequest & { readonly treeSeed: string | undefined } {
  const parsed = parsedRequest(readFileSync(file, 'utf8'));
  return {
    cruiser: textOf(fieldOf(parsed, 'cruiser')),
    patterns: listOf(fieldOf(parsed, 'patterns')).map(textOf),
    config: textOf(fieldOf(parsed, 'config')),
    exclude: optionalText(fieldOf(parsed, 'exclude')),
    includeOnly: optionalText(fieldOf(parsed, 'includeOnly')),
    treeSeed: optionalText(fieldOf(parsed, 'treeSeed')),
  };
}

async function graphText(file: string): Promise<string> {
  const request = requestOf(file);
  seedTreesFrom(request.treeSeed);
  const cruiser = cruiserAt(path.resolve(request.cruiser));
  const settings = await cliSettings(request, cruiser);
  const ownSteps = process.env[ENGINE_SWITCH] !== 'off';
  return cruiseGraph({ patterns: request.patterns, settings, ownSteps }, cruiser);
}

try {
  const text = await graphText(textOf(process.argv[2]));
  process.exitCode = 0;
  writeFileSync(STDOUT_DESCRIPTOR, text);
} catch (error) {
  const message = String(property(error, 'message'));
  writeFileSync(STDERR_DESCRIPTOR, `\n  ${styleText('red', 'ERROR')}: ${message}\n`);
  process.exitCode = 1;
}
