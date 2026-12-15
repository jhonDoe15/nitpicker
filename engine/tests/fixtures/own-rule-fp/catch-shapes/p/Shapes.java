package p;

import java.io.File;
import java.io.IOException;
import java.io.Writer;
import java.util.Collections;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.Set;
import javax.persistence.NoResultException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Each harmless catch shape sits next to the real defect it looks like; the real ones say "reported". */
public class Shapes {
    private static final Logger LOG = LoggerFactory.getLogger(Shapes.class);
    private int failures;
    private Errors errors;
    private Store store;
    private Store local;

    enum Level { LOW, HIGH }

    void recordsValidationError(String raw) {
        try {
            store.port(Integer.parseInt(raw));
        } catch (RuntimeException e) {
            errors.addError("port", "invalid port");
        }
    }

    void countsFailure() {
        try {
            store.sync();
        } catch (IOException e) {
            LOG.warn("sync failed", e);
            failures++;
        }
    }

    Long parsesWithDefault(String text) {
        try {
            return Long.parseLong(text);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    Level enumWithDefault(String text) {
        Level level;
        try {
            level = Level.valueOf(text);
        } catch (IllegalArgumentException e) {
            level = Level.LOW;
        }
        return level;
    }

    void parsesThenWrites(String text) {
        try {
            long id = Long.parseLong(text);
            store.remove(id);
        } catch (NumberFormatException e) { // reported: the write is skipped too
            LOG.warn("bad id {}", text, e);
        }
    }

    String notFound(Query query) {
        try {
            return query.single();
        } catch (NoResultException e) {
            return null;
        }
    }

    String firstOrNull(List<String> names) {
        try {
            return names.iterator().next();
        } catch (NoSuchElementException e) {
            return null;
        }
    }

    String statusFailsOpen(Query query) {
        try {
            return query.single();
        } catch (RuntimeException e) { // reported: a null status passes the lock check
            LOG.error("lookup failed", e);
            return null;
        }
    }

    void sentinelChecked(Query query) {
        String found = null;
        try {
            found = query.single();
        } catch (RuntimeException e) {
            LOG.error("call failed", e);
        }
        if (found == null) {
            errors.addMessage("call failed");
            return;
        }
        store.keep(found);
    }

    void sentinelCheckedEmpty(Query query) {
        List<String> found = null;
        try {
            found = query.all();
        } catch (RuntimeException e) {
            LOG.error("call failed", e);
        }
        if (found == null || found.isEmpty()) {
            throw new IllegalStateException("nothing found");
        }
        store.keepAll(found);
    }

    void sentinelOnlySometimes(Query query, boolean strict) {
        String owner = null;
        try {
            owner = query.single();
        } catch (RuntimeException e) { // reported: only strict callers stop on the missing owner
            LOG.error("owner lookup failed", e);
        }
        if (strict && owner == null) {
            return;
        }
        if (owner != null) {
            store.guard(owner);
        }
        store.remove(1L);
    }

    void defaultFeedsDeny(Query query) {
        String status;
        try {
            status = query.single();
        } catch (RuntimeException e) { // reported: the deny check reads the null as "not locked"
            LOG.error("x", e);
            status = null;
        }
        if ("LOCKED".equals(status)) {
            errors.addMessage("denied");
        }
    }

    boolean isValidRange(String text) {
        try {
            store.parseRange(text);
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    boolean canDelete(long id) {
        try {
            return store.unused(id);
        } catch (RuntimeException e) {
            LOG.warn("check failed", e);
            return false;
        }
    }

    boolean hasRulesUsing(long id) {
        try {
            return store.used(id);
        } catch (RuntimeException e) { // reported: false lets the range be deleted
            LOG.warn("check failed", e);
            return false;
        }
    }

    boolean canEdit(long id) {
        try {
            return store.unused(id);
        } catch (RuntimeException e) { // reported: true allows the edit
            return true;
        }
    }

    void closesQuietly(AutoCloseable resource, File temp) {
        try {
            resource.close();
            temp.delete();
        } catch (Exception e) {
            LOG.debug("cleanup failed", e);
        }
    }

    void closesWriter(Writer writer) {
        try {
            writer.close();
        } catch (IOException e) { // reported: close flushes, so data can be lost
            LOG.warn("close failed", e);
        }
    }

    void cleansUpAfterWork(AutoCloseable resource) {
        try {
            store.sync();
            resource.close();
        } catch (Exception e) { // reported: the sync failure is lost too
            LOG.warn("failed", e);
        }
    }

    String fallsBack(long id) {
        try {
            return store.read(id);
        } catch (RuntimeException e) {
            LOG.warn("primary unavailable; falling back to local copy", e);
        }
        return local.read(id);
    }

    List<String> emptyAfterFailure(Query query) {
        try {
            return query.all();
        } catch (RuntimeException e) { // reported: an empty list drives the deletes below
            LOG.warn("fetch failed", e);
        }
        return Collections.emptyList();
    }

    void deletesMissing(Query query, Set<String> stored) {
        stored.removeAll(fetch(query));
        stored.forEach(store::delete);
    }

    List<String> fetch(Query query) {
        try {
            return query.all();
        } catch (RuntimeException e) { // reported: a failed fetch deletes everything stored
            LOG.error("fetch failed", e);
            return Collections.emptyList();
        }
    }

    interface Query {
        String single();
        List<String> all();
    }

    interface Errors {
        void addError(String field, String message);
        void addMessage(String message);
    }

    interface Store {
        void port(int port);
        void sync() throws IOException;
        void remove(long id);
        void keep(String value);
        void keepAll(List<String> values);
        void guard(String owner);
        void parseRange(String text);
        boolean unused(long id);
        boolean used(long id);
        String read(long id);
        void delete(String value);
    }
}
