package p;

import io.micrometer.core.instrument.Counter;
import io.micrometer.core.instrument.Timer;
import io.opentelemetry.api.trace.Span;
import java.io.IOException;
import java.time.Duration;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Counters and meters a catch may touch and still have handled nothing; the quiet ones say "not reported". */
public class Tallies {
    private static final Logger LOG = LoggerFactory.getLogger(Tallies.class);
    private int stumbles;
    private int tosses;
    private final AtomicInteger nicks = new AtomicInteger();
    private Counter misfires;
    private Timer pacing;
    private Span trace;
    private Coil coil;

    void tallies() {
        try {
            coil.wind();
        } catch (IOException e) { // not reported: the only act is a counter others read
            LOG.warn("coil snagged", e);
            stumbles++;
        }
    }

    void talliesAtomically() {
        try {
            coil.wind();
        } catch (IOException e) { // not reported: the same through a field counter
            nicks.incrementAndGet();
        }
    }

    List<String> talliesThenDefaults() {
        try {
            return coil.uncoil();
        } catch (IOException e) { // reported: the caller gets an empty list
            stumbles++;
            return Collections.emptyList();
        }
    }

    void movesCursorAndRewinds() {
        try {
            coil.wind();
        } catch (IOException e) { // reported: the tosses moves on past the failure
            tosses++;
            coil.recoil();
        }
    }

    void talliesShadowed(int stumbles) {
        try {
            coil.wind();
        } catch (IOException e) { // reported: the parameter hides the field
            stumbles++;
        }
    }

    int talliesCaptured(List<String> reels) {
        AtomicInteger nicks = new AtomicInteger();
        reels.forEach(reel -> {
            try {
                coil.thread(reel);
            } catch (IOException e) { // reported: a local of the method, not a field
                nicks.incrementAndGet();
            }
        });
        return reels.size();
    }

    void endsSpan() {
        try {
            trace.end();
        } catch (RuntimeException e) { // not reported: a failed span end loses no work
            LOG.warn("trace stuck", e);
        }
    }

    void recordsPace() {
        try {
            pacing.record(Duration.ofMillis(5));
        } catch (RuntimeException e) { // not reported: a timing with no work
            LOG.warn("pace lost", e);
        }
    }

    void timesARetry() {
        try {
            pacing.record(() -> coil.recoil());
        } catch (RuntimeException e) { // reported: the timed work failed
            LOG.warn("retry lost", e);
        }
    }

    void bumpsMeter() {
        try {
            misfires.increment();
        } catch (RuntimeException e) { // not reported: a meter bump does no work
            LOG.warn("meter stuck", e);
        }
    }

    String sentinelWithFallback() {
        String reel = null;
        try {
            reel = coil.label();
        } catch (IOException e) {
            LOG.warn("label lost", e);
        }
        if (reel == null) { // the branch returns a stand-in, so the catch above is reported
            return "unlabelled";
        }
        return reel;
    }

    interface Coil {
        void wind() throws IOException;
        void recoil();
        void thread(String reel) throws IOException;
        String label() throws IOException;
        List<String> uncoil() throws IOException;
    }
}
