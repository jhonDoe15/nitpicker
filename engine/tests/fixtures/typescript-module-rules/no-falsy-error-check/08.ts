import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
try { run(); } catch (e) { if (typeof e !== "object") { log(e); } }