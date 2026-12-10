export function f0() { try { run(); } catch (error) { replies.postMessage({ id, failure: String(error) }); } }
export function f1() { for (const f of files) { try { run(f); } catch (e) { errors.push(`${f}: ${e}`); continue; } } }
export function f2() { try { run(); } catch (error) { state.error = String(error); } }
export function f3() { try { return run(); } catch (error) { return String(error); } }
export function f4() { try { run(); } catch (error) { cb(`${error}`); } }
export function f5() { try { return run(); } catch (error) { logger.warn(error); return String(error); } }
export function f6() { try { run(); } catch (error) { notify(error.message); } }
export function f7() { try { run(); } catch (error) { audit.warn(error?.message, { error }); } }
export function f8() { try { run(); } catch (error) { void String(error); } }
export function f9() { try { run(); } catch (error) { logger.warn(String(error)); } }
export function f10() { try { run(); } catch (error) { log.info(`failed: ${error}`); } }
export function f11() { try { run(); } catch (error) { String(error); } }
