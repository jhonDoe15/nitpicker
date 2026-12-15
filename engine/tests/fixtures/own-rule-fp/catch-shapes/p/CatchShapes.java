package p;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.Writer;
import java.util.Collections;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.Set;
import javax.persistence.NoResultException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Each harmless catch shape sits next to the real defect it looks like; the real ones say "reported". */
public class CatchShapes {
    private static final Logger LOG = LoggerFactory.getLogger(CatchShapes.class);
    private int failures;
    private Remarks remarks;
    private Ledger ledger;
    private Ledger backupCopy;

    enum Level { LOW, HIGH }

    void recordsValidationError(String raw) {
        try {
            ledger.dock(Integer.parseInt(raw));
        } catch (RuntimeException e) {
            remarks.addError("dock", "dock out of reach");
        }
    }

    void countsFailure() {
        try {
            ledger.replicate();
        } catch (IOException e) {
            LOG.warn("replica lagged", e);
            failures++;
        }
    }

    Long parsesWithDefault(String raw) {
        try {
            return Long.parseLong(raw);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    Level enumWithDefault(String raw) {
        Level level;
        try {
            level = Level.valueOf(raw);
        } catch (IllegalArgumentException e) {
            level = Level.LOW;
        }
        return level;
    }

    void parsesThenWrites(String raw) {
        try {
            long id = Long.parseLong(raw);
            ledger.strike(id);
        } catch (NumberFormatException e) { // reported: the write is skipped too
            LOG.warn("odd tag {}", raw, e);
        }
    }

    String notFound(Quarry quarry) {
        try {
            return quarry.one();
        } catch (NoResultException e) {
            return null;
        }
    }

    String firstOrNull(List<String> tags) {
        try {
            return tags.iterator().next();
        } catch (NoSuchElementException e) {
            return null;
        }
    }

    String statusFailsOpen(Quarry quarry) {
        try {
            return quarry.one();
        } catch (RuntimeException e) { // reported: a null status passes the lock check
            LOG.error("quarry came back dry", e);
            return null;
        }
    }

    void sentinelChecked(Quarry quarry) {
        String hit = null;
        try {
            hit = quarry.one();
        } catch (RuntimeException e) {
            LOG.error("quarry stalled", e);
        }
        if (hit == null) {
            remarks.addRemark("quarry stalled");
            return;
        }
        ledger.stash(hit);
    }

    void sentinelCheckedEmpty(Quarry quarry) {
        List<String> hit = null;
        try {
            hit = quarry.every();
        } catch (RuntimeException e) {
            LOG.error("quarry stalled", e);
        }
        if (hit == null || hit.isEmpty()) {
            throw new IllegalStateException("quarry empty");
        }
        ledger.stashAll(hit);
    }

    void sentinelOnlySometimes(Quarry quarry, boolean picky) {
        String steward = null;
        try {
            steward = quarry.one();
        } catch (RuntimeException e) { // reported: only strict callers stop on the missing owner
            LOG.error("steward hunt stalled", e);
        }
        if (picky && steward == null) {
            return;
        }
        if (steward != null) {
            ledger.hedge(steward);
        }
        ledger.strike(1L);
    }

    void defaultFeedsDeny(Quarry quarry) {
        String phase;
        try {
            phase = quarry.one();
        } catch (RuntimeException e) { // reported: the deny check reads the null as "not locked"
            LOG.error("q", e);
            phase = null;
        }
        if ("FROZEN".equals(phase)) {
            remarks.addRemark("turned away");
        }
    }

    boolean isValidRange(String raw) {
        try {
            ledger.readSpan(raw);
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    boolean canDelete(long id) {
        try {
            return ledger.vacant(id);
        } catch (RuntimeException e) {
            LOG.warn("tally drifted", e);
            return false;
        }
    }

    boolean hasRulesUsing(long id) {
        try {
            return ledger.claimed(id);
        } catch (RuntimeException e) { // reported: false lets the range be deleted
            LOG.warn("tally drifted", e);
            return false;
        }
    }

    boolean mayRetitle(long id) {
        try {
            return ledger.vacant(id);
        } catch (RuntimeException e) { // reported: true allows the edit
            return true;
        }
    }

    void closesQuietly(InputStream source, File scratchFile) {
        try {
            source.close();
            scratchFile.delete();
        } catch (Exception e) {
            LOG.debug("sweep stumbled", e);
        }
    }

    void closesWriter(Writer scribe) {
        try {
            scribe.close();
        } catch (IOException e) { // reported: close flushes, so data can be lost
            LOG.warn("latch stuck", e);
        }
    }

    void cleansUpAfterWork(AutoCloseable source) {
        try {
            ledger.replicate();
            source.close();
        } catch (Exception e) { // reported: the sync failure is lost too
            LOG.warn("stumbled", e);
        }
    }

    String fallsBack(long id) {
        try {
            return ledger.tug(id);
        } catch (RuntimeException e) {
            LOG.warn("main ledger asleep; using the backup", e);
        }
        return backupCopy.tug(id);
    }

    List<String> emptyAfterFailure(Quarry quarry) {
        try {
            return quarry.every();
        } catch (RuntimeException e) { // reported: an empty list drives the deletes below
            LOG.warn("haul came back short", e);
        }
        return Collections.emptyList();
    }

    void deletesMissing(Quarry quarry, Set<String> kept) {
        kept.removeAll(haul(quarry));
        kept.forEach(ledger::shred);
    }

    List<String> haul(Quarry quarry) {
        try {
            return quarry.every();
        } catch (RuntimeException e) { // reported: a failed fetch deletes everything stored
            LOG.error("haul came back short", e);
            return Collections.emptyList();
        }
    }

    interface Quarry {
        String one();
        List<String> every();
    }

    interface Remarks {
        void addError(String field, String message);
        void addRemark(String message);
    }

    interface Ledger {
        void dock(int dock);
        void replicate() throws IOException;
        void strike(long id);
        void stash(String value);
        void stashAll(List<String> values);
        void hedge(String steward);
        void readSpan(String raw);
        boolean vacant(long id);
        boolean claimed(long id);
        String tug(long id);
        void shred(String value);
    }
}
