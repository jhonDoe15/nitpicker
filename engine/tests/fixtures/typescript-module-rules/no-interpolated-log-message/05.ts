import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
log.debug(('loaded ' + id) as string);