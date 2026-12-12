import { text } from 'node:stream/consumers';
import { pathToFileURL } from 'node:url';
import { textsOf } from '../../../../../shared/values/readers.mts';

async function importFailure(file: string): Promise<string | undefined> {
  try {
    await import(pathToFileURL(file).href);
    return undefined;
  } catch (error) {
    return `${file}: ${error instanceof Error ? error.message : String(error)}`;
  }
}

for (const file of textsOf(JSON.parse(await text(process.stdin)))) {
  const failure = await importFailure(file);
  if (failure !== undefined) {
    process.stdout.write(`${failure}\n`);
  }
}
