import { logger } from './logger';

export async function run(work: () => Promise<void>) {
  try {
    await work();
  } catch (error) {
    logger.error('work failed', error);
    logger.error(error, 'work failed');
    logger.error(`work failed`, error);
    logger.warn(error, `work ${1} failed`);
    logger.error('work failed', (error as Error));
    logger.error('work failed', error.message);
    logger.error(error);
    logger.error('work failed', error, 1);
    logger.error('work failed' /* why */, error);
    logger.error(String(error), error);
    const failure = error;
    logger.info('again', failure);
  }
}
