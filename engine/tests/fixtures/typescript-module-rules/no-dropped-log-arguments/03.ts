import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { createLogger } from 'winston';
const logger = createLogger();
logger.info('loaded %s', 'x');