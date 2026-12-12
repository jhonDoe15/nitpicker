import winston from 'winston';
const log = winston.createLogger({ format: winston.format.combine(winston.format.splat()) });
log.warn('retry ' + attempt);