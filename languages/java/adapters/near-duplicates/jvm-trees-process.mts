import { readFileSync } from 'node:fs';
import { jvmTrees } from './batches/tree-request.mts';

process.stdout.write(JSON.stringify(await jvmTrees(JSON.parse(readFileSync(0, 'utf8')))));
