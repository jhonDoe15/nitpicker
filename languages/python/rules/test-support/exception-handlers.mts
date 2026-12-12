export function handler(
  body: string,
  caught = 'asyncio.CancelledError',
  imports = 'import asyncio',
): string {
  return [
    imports,
    'async def run(operation, ready):',
    '    try:',
    '        await operation()',
    `    except ${caught} as error:`,
    ...body.split('\n').map((line) => `        ${line}`),
    '',
  ].join('\n');
}

export const lost = ['cancellation-not-propagated:5 except asyncio.CancelledError'];

export const STDLIB_LOGGER = 'import logging\n\nlogger = logging.getLogger(__name__)\n\n';
export const LOGURU_LOGGER = 'from loguru import logger\n\n';
export const STRUCTLOG_LOGGER = 'import structlog\n\nlog = structlog.get_logger()\n\n';
