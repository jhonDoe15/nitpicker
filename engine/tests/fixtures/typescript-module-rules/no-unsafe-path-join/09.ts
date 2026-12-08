import pino from 'pino';
const log = pino();
import { readFileSync } from "node:fs"; import path from "node:path"; export function f(name) { return readFileSync(path.join("/srv", decodeURIComponent(name))); }