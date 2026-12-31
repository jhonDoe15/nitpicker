import path from 'node:path';
import { compareProject } from './measure.mts';

process.exitCode = await compareProject(process.argv.slice(2), {
  environment: process.env,
  nitpicker: path.join(import.meta.dirname, '../../core/cli.mts'),
  stdout: (text) => process.stdout.write(text),
  stderr: (text) => process.stderr.write(text),
});
