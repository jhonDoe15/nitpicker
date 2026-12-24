import url from './url.mjs';
import fs from 'node:fs';

if (import.meta.url === url.pathToFileURL(process.argv[1]).href) run();
if (import.meta.url === url.pathToFileURL(fs.realpathSync(process.argv[1])).href) run();
