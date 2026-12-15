package p;

import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.concurrent.Future;
import java.util.concurrent.locks.Lock;
import javax.persistence.NoResultException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** The real defects nearest to the harmless shapes in Shapes.java; the ones that stay quiet say "not reported". */
public class Twins {
    private static final Logger LOG = LoggerFactory.getLogger(Twins.class);
    private Store store;
    private Store local;

    void countsLocally() {
        int misses = 0;
        try {
            store.sync();
        } catch (IOException e) { // reported: a local count nobody reads after the method
            LOG.warn("sync failed", e);
            misses++;
        }
        store.note(misses);
    }

    void notFoundThenWrites(Query query) {
        try {
            String owner = query.single();
            store.remove(1L);
            store.keep(owner);
        } catch (NoResultException e) { // reported: the writes are skipped too
            LOG.warn("no owner", e);
        }
    }

    void missingFile(Query query) {
        try {
            store.load(query.single());
        } catch (FileNotFoundException e) { // reported: a missing file is a failure here
            LOG.warn("no file", e);
        }
    }

    void sentinelReassigned(Query query, String cached) {
        String found = null;
        try {
            found = query.single();
        } catch (RuntimeException e) { // reported: the cached value hides the failure
            LOG.error("call failed", e);
        }
        found = cached;
        if (found == null) {
            return;
        }
        store.keep(found);
    }

    void cancelsOrder(Order order) {
        try {
            order.cancel();
        } catch (RuntimeException e) { // reported: a business cancel, not cleanup
            LOG.warn("cancel failed", e);
        }
    }

    void releasesLock(Lock lock, Future<?> task) {
        try {
            lock.unlock();
            task.cancel(true);
        } catch (RuntimeException e) { // not reported: cleanup by type
            LOG.debug("cleanup failed", e);
        }
    }

    String fallsBackElsewhere(long id) {
        try {
            return store.read(id);
        } catch (RuntimeException e) { // reported: a different call, not the same read from a copy
            LOG.warn("read failed", e);
        }
        return local.label(id);
    }

    interface Order {
        void cancel();
    }

    interface Query {
        String single();
    }

    interface Store {
        void sync() throws IOException;
        void note(int count);
        void remove(long id);
        void keep(String value);
        void load(String name) throws FileNotFoundException;
        String read(long id);
        String label(long id);
    }
}
