package shop.wiring;

import java.time.Clock;
import java.time.Instant;

public class Receipts {

    private final Clock clock;

    public Receipts(Clock clock) {
        this.clock = clock;
    }

    public Instant issuedAt() {
        return clock.instant();
    }

    public long number() {
        return System.currentTimeMillis(); // violation: BypassedCollaborator
    }
}
