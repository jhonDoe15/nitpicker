package p;

import java.io.FileNotFoundException;
import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.ObjectMapper;
import java.io.IOException;
import java.io.ObjectOutput;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.Future;
import java.util.concurrent.locks.Lock;
import javax.persistence.NoResultException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** The real defects nearest to the harmless shapes in CatchShapes.java; the ones that stay quiet say "not reported". */
public class Twins {
    private static final Logger LOG = LoggerFactory.getLogger(Twins.class);
    private Ledger ledger;
    private Ledger backupCopy;
    private int pendingSends;

    void countsLocally() {
        int skipsSeen = 0;
        try {
            ledger.replicate();
        } catch (IOException e) { // reported: a local count nobody reads after the method
            LOG.warn("replica lagged", e);
            skipsSeen++;
        }
        ledger.jot(skipsSeen);
    }

    void notFoundThenWrites(Quarry quarry) {
        try {
            String steward = quarry.one();
            ledger.strike(1L);
            ledger.stash(steward);
        } catch (NoResultException e) { // reported: the writes are skipped too
            LOG.warn("no steward", e);
        }
    }

    void missingFile(Quarry quarry) {
        try {
            ledger.load(quarry.one());
        } catch (FileNotFoundException e) { // reported: a missing file is a failure here
            LOG.warn("no scroll", e);
        }
    }

    void sentinelReassigned(Quarry quarry, String spareCopy) {
        String hit = null;
        try {
            hit = quarry.one();
        } catch (RuntimeException e) { // reported: the cached value hides the failure
            LOG.error("quarry stalled", e);
        }
        hit = spareCopy;
        if (hit == null) {
            return;
        }
        ledger.stash(hit);
    }

    void cancelsOrder(Trapdoor trapdoor) {
        try {
            trapdoor.cancel();
        } catch (RuntimeException e) { // reported: a business cancel, not cleanup
            LOG.warn("trapdoor stuck", e);
        }
    }

    void releasesLock(Lock lock, Future<?> job) {
        try {
            lock.unlock();
            job.cancel(true);
        } catch (RuntimeException e) { // not reported: cleanup by type
            LOG.debug("sweep stumbled", e);
        }
    }

    String fallsBackElsewhere(long id) {
        try {
            return ledger.tug(id);
        } catch (RuntimeException e) { // reported: a different call, not the same read from a copy
            LOG.warn("tug stalled", e);
        }
        return backupCopy.heading(id);
    }

    void sentinelGetsDefault(Quarry quarry) {
        String hit = null;
        try {
            hit = quarry.one();
        } catch (RuntimeException e) { // reported: the default makes the null check dead
            LOG.error("quarry stalled", e);
            hit = "nobody";
        }
        if (hit == null) {
            throw new IllegalStateException("absent");
        }
        ledger.stash(hit);
    }

    List<String> sentinelAnswersEmpty(Quarry quarry) {
        List<String> hit = null;
        try {
            hit = quarry.every();
        } catch (RuntimeException e) { // reported: the empty list is the same default, one step later
            LOG.error("quarry stalled", e);
        }
        if (hit == null) {
            return Collections.emptyList();
        }
        return hit;
    }

    String writes(ObjectMapper codec, Object payload) {
        try {
            return codec.writeValueAsString(payload);
        } catch (JsonProcessingException e) { // reported: a failed write is not a parse with a default
            LOG.error("packing stumbled", e);
            return null;
        }
    }

    Object reads(ObjectMapper codec, String raw) {
        try {
            return codec.readTree(raw);
        } catch (JsonProcessingException e) { // not reported: a parse with a default
            return null;
        }
    }

    void countsDown() {
        try {
            ledger.replicate();
        } catch (IOException e) { // reported: a decrement records no failure
            LOG.error("courier stumbled", e);
            pendingSends--;
        }
    }

    void closesObjectOutput(ObjectOutput out) {
        try {
            out.close();
        } catch (IOException e) { // reported: close can flush buffered data
            LOG.warn("latch stuck", e);
        }
    }

    interface Trapdoor {
        void cancel();
    }

    interface Quarry {
        String one();
        List<String> every();
    }

    interface Ledger {
        void replicate() throws IOException;
        void jot(int count);
        void strike(long id);
        void stash(String value);
        void load(String name) throws FileNotFoundException;
        String tug(long id);
        String heading(long id);
    }
}
