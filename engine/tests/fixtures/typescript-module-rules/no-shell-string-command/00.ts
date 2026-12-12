import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
import { spawn } from "node:child_process"; spawn("sh", ["-c", `git log ${ref}`]);