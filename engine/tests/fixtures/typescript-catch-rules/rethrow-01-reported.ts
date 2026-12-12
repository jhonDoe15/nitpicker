export function a() { try { run(); } catch (error) { logger.error({ err: error }, 'failed'); throw error; } }
export function b() { try { run(); } catch (error) { console.warn('failed', error.message); throw new Failure('x', { cause: error }); } }
export function c() { try { run(); } catch (error) { logger.fatal(`failed ${error}`); throw new Failure(error); } }
export function d() { try { run(); } catch (error) { console.error(error); cleanup(); throw error as Error; } }
export async function e() { try { run(); } catch (error) { await logger.error(error); throw new Failure('x', { cause: error }); } }
export function f() { try { run(); } catch (error) { logger?.warn(String(error)); throw Object.assign(new Error('x'), { cause: error }); } }
