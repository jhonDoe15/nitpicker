import { readFileSync } from 'node:fs';
import { requestedSpans } from './spans-request.mts';

process.stdout.write(JSON.stringify(await requestedSpans(JSON.parse(readFileSync(0, 'utf8')))));
