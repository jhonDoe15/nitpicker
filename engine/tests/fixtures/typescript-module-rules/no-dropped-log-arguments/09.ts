import winston from 'winston';
const log = winston.createLogger({ format: winston.format.combine(winston.format.splat()) });
import { createLogger } from 'winston';
const logger = createLogger();
logger.info('loaded %s', 'x');