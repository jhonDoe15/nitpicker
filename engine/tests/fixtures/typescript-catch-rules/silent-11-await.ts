export async function a() { try { await run(); } catch (error) { await logger.error(error); } }
export async function b() { try { await run(); } catch (error) { await handle(error); } }
export async function c() { try { await run(); } catch { return { retry: true }; } }
export async function d() { try { await run(); } catch (error) { res.status(500).send(String(error)); } }
export const e = async () => { try { await run(); } catch (error) { console.error(error); } };
export class F { m() { try { run(); } catch (error) { this.logger.warn(error); } } }
export class G { m() { try { run(); } catch (error) { this.failures.push(error); } } }
