export function a(id: string) { try { run(); } catch (e) { const list = byId.get(id); list.push(String(e)); } }
export function b(id: string) { try { run(); } catch (e) { const span = getActiveSpan(); span.set('error', String(e)); } }
export function c() { try { run(); } catch (e) { const parts = []; parts.push(String(e)); logger.error(parts); } } // swallowed
function note(e: unknown, done: (e: unknown) => void) { logger.error(e); done(e); }
export function d() { try { run(); } catch (e) { note(e, reject); } }
export function f() { try { run(); } catch (e) { if (e.isOperational) { logger.warn(e); } else { logger.error(e); } } }
export function g() { try { run(); } catch (e) { if (!e.silent) logger.error(e); } }
export function h() { try { run(); } catch (e) { if (e && e.isOperational) logger.error(e); } }
export function i() { try { run(); } catch (e) { if (e.message) logger.error(e); } } // swallowed
let errors = 0;
function count(e: unknown) { logger.error(e); errors++; }
export function j() { try { run(); } catch (e) { count(e); } }
export function k() { try { run(); } catch (e) { console.error(pc.red(String(e))); } } // swallowed
export function l() { try { run(); } catch (e) { logger.warn({ errorType: kindOf(e) }, 'close failed'); } } // swallowed
export function m() { try { run(); } catch (e) { logger.error(captureException(e)); } }
export function n() { try { run(); } catch (e) { HTTPLogger.error(e); } } // swallowed
export function o() { try { run(); } catch (e) { DBLog.error(e); logger2.error(e); log4js.error(e); } } // swallowed
export function p(job: string) { try { run(); } catch { states.set(job, 'rejected'); } }
function tell(e: unknown) { if (!notify(e)) { logger.debug(e); } }
export function q() { try { run(); } catch (e) { tell(e); } }
function asked(e: unknown) { const told = notify(e); logger.debug(told); }
export function r() { try { run(); } catch (e) { asked(e); } }
class Server {
  onBody(_body: unknown) {}
  private drop(_body: unknown) {}
  s() { try { run(); } catch (e) { this.onBody(e); } }
  t() { try { run(); } catch (e) { this.drop(e); } } // swallowed
}
export function u(text: string) { try { return Schema.canDecode(text) ? JSON.parse(text) : null; } catch { return null; } }
function skips(e: unknown) { if (e instanceof MissingFileError) { return; } logger.warn(e); }
export function v() { try { run(); } catch (e) { skips(e); } }
function plain(e: unknown) { if (e instanceof Error) { logger.warn(e.message); return; } logger.warn(e); }
export function w() { try { run(); } catch (e) { plain(e); } } // swallowed
export function x() { try { run(); } catch (e) { logOrRethrow(e); } }
class Job {
  protected onFailed(e: unknown) { logger.error(e); }
  protected logFailed(e: unknown) { logger.error(e); }
  y() { try { run(); } catch (e) { this.onFailed(e); } }
  z() { try { run(); } catch (e) { this.logFailed(e); } } // swallowed
}
function aborted(e: unknown) { if (isAbortError(e)) return; logger.error(e); }
export function k1() { try { run(); } catch (e) { aborted(e); } }
function cancelled(e: unknown) { if (axios.isCancel(e)) { logger.debug('cancelled'); } else { logger.error(e); } }
export function k2() { try { run(); } catch (e) { cancelled(e); } }
function coded(e: any) { const { code } = e; if (code === 'ENOENT') { return; } logger.error(e); }
export function k3() { try { run(); } catch (e) { coded(e); } }
function cast(e: unknown) { const err = e as any; if (err.code === 'ENOENT') { return; } logger.error(e); }
export function k4() { try { run(); } catch (e) { cast(e); } }
let verbose = false;
function chatty(e: any) { if (verbose && e != null) { logger.error(e.stack); } if (e.message) { logger.error(e); } }
export function k5() { try { run(); } catch (e) { chatty(e); } } // swallowed
export async function k6() { try { run(); } catch (e) { logger.info('sent', await respond(e)); } }
export function t1() { try { run(); } catch (e) { cleanup(); } } // swallowed
export function t2() { try { run(); } catch (e) { closeAll(); } } // swallowed
function guarded(e: unknown) { if (noScheduler()) { return; } logger.warn(e); }
export function g1() { try { run(); } catch (e) { guarded(e); } } // swallowed
