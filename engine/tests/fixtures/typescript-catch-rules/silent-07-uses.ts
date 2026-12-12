export function a() { try { run(); } catch (error) { failures.push(error); } }
export function b() { try { run(); } catch (error) { last = error; } }
export function c() { try { run(); } catch (error) { if (error.code === 'ENOENT') { create(); } } }
export function d() { try { run(); } catch (error) { next(error); } }
export function e() { try { run(); } catch (error) { const detail = error.message; record(detail); } }
export function f() { try { run(); } catch ({ message }) { record(message); } }
export function g() { try { run(); } catch ({ message }) { logger.warn(message); } }
export function h() { try { run(); } catch (error) { if (error instanceof TypeError) { handle(); } } }
export function i() { try { run(); } catch (error) { record(error as Error); } }
export function j() { try { run(); } catch (error) { logger.warn('x'); record(error!); } }
