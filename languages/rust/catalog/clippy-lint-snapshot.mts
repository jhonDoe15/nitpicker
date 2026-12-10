import { writeFileSync } from 'node:fs';
import { CLIPPY_LINTS_FILE, clippyLintSnapshot, commandOutput } from './clippy-lints.mts';

writeFileSync(CLIPPY_LINTS_FILE, clippyLintSnapshot(commandOutput));
