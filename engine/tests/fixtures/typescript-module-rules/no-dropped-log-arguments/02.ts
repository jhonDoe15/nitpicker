import winston from 'winston';
const log = winston.createLogger({});
const logger = winston.createLogger({ format: winston.format.json() });
log.info('100%% of %s', name);