import { describe, expect, it } from 'vitest';
import { recordingLedger } from '../test-support/recording-ledger.mts';
import { sizedReservation } from './reservation.mts';

function ledger(): ReturnType<typeof recordingLedger> {
  return recordingLedger({ weighedReleases: true });
}

function granted(): Promise<void> {
  return new Promise((resolve) => setImmediate(resolve));
}

describe('sized reservation', () => {
  it('leases its floor at once and keeps it while the measured size is below it', async () => {
    const memory = ledger();
    const reservation = sizedReservation(memory, { floor: 3072, cap: 7000 });
    reservation.resize(1000, 0);
    reservation.resize(undefined, 0);
    await granted();
    expect(memory.events).toEqual(['lease 3072']);
  });

  it('follows the measured size above its floor in steps, less what the calls already lease', async () => {
    const memory = ledger();
    const reservation = sizedReservation(memory, { floor: 3072, cap: 7000 });
    reservation.resize(4000, 0);
    await granted();
    reservation.resize(4050, 0);
    reservation.resize(5000, 1280);
    await granted();
    reservation.resize(3000, 0);
    await granted();
    expect(memory.events).toEqual([
      'lease 3072',
      'lease 1024',
      'release 1024',
      'lease 768',
      'release 768',
    ]);
  });

  it('keeps what it holds while it asks for more', async () => {
    const memory = ledger();
    const reservation = sizedReservation(memory, { floor: 3072, cap: 7000 });
    reservation.resize(4000, 0);
    reservation.resize(4500, 0);
    await granted();
    reservation.resize(3500, 0);
    await granted();
    expect(memory.events).toEqual([
      'lease 3072',
      'lease 1024',
      'lease 512',
      'release 512',
      'release 1024',
      'lease 512',
    ]);
  });

  it('never leases more than its cap, nor a floor above it', async () => {
    const memory = ledger();
    const reservation = sizedReservation(memory, { floor: 3072, cap: 4000 });
    reservation.resize(20_000, 0);
    await granted();
    const small = ledger();
    sizedReservation(small, { floor: 3072, cap: 2000 }).resize(20_000, 0);
    await granted();
    expect([memory.events, small.events]).toEqual([['lease 3072', 'lease 928'], ['lease 2000']]);
  });

  it('gives everything back once, and resizes nothing after that', async () => {
    const memory = ledger();
    const reservation = sizedReservation(memory, { floor: 3072, cap: 7000 });
    reservation.resize(4000, 0);
    await granted();
    reservation.release();
    reservation.release();
    reservation.resize(6000, 0);
    await granted();
    expect(memory.events).toEqual(['lease 3072', 'lease 1024', 'release 1024', 'release 3072']);
  });
});
