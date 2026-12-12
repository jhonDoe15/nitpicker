import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
import { writeFileSync } from "node:fs"; import { join } from "node:path"; export const f = (name) => writeFileSync(join(base, name), "x");