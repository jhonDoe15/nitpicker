export function f0() { try { run(); } catch (error) { ok = false; } }
export function f1() { try { run(); } catch (error) { failed++; } }
export function f2() { try { run(); } catch (error) { failed += 1; } }
export function f3() { try { run(); } catch (error) { process.exitCode = 1; } }
export function f4() { try { run(); } catch (error) { this.failed = true; } }
export function f5() { try { run(); } catch (error) { state.failures.count = 1; } }
export function f6() { try { run(); } catch (error) { let count = 0; count++; } }
export function f7() { try { run(); } catch (error) { const row = {}; row.failed = true; } }
export function f8() { try { run(); } catch (error) { const [first] = []; first.seen = true; } }
export function f9() { try { run(); } catch (error) { items.forEach(() => { failed = true; }); } }
