import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
import * as cp from "node:child_process"; cp.exec(command);