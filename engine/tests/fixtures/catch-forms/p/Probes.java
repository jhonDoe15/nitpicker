package p;

import java.util.AbstractSet;
import java.util.Collection;
import java.util.Iterator;
import java.util.Map;

class Probes<K> extends AbstractSet<K> {
    private final Map<K, String> backing = null;
    private final Collection<K> members = null;
    private final Store store = null;
    private static final org.slf4j.Logger LOG = org.slf4j.LoggerFactory.getLogger(Probes.class);

    @Override
    public boolean contains(Object element) {
        try {
            return super.contains(element);
        } catch (ClassCastException | NullPointerException e) {
            return false;
        }
    }

    String find(Object key) {
        try {
            return backing.get(key);
        } catch (ClassCastException e) {
            return null;
        }
    }

    boolean hasKey(K key) {
        try {
            return backing.keySet().contains(key);
        } catch (ClassCastException e) {
            return false;
        } catch (NullPointerException e) {
            return false;
        }
    }

    boolean same(Collection<?> other) {
        try {
            return containsAll(other);
        } catch (NullPointerException unused) {
            return false;
        } catch (ClassCastException unused) {
            return false;
        }
    }

    int position(java.util.List<K> list, K key) {
        try {
            return list.indexOf(key);
        } catch (ClassCastException e) {
            return -1;
        }
    }

    boolean onlyNull(Object key) {
        try {
            return backing.containsKey(key);
        } catch (NullPointerException e) { // swallowed
            return false;
        }
    }

    boolean tooWide(Object key) {
        try {
            return backing.containsKey(key);
        } catch (RuntimeException e) { // swallowed
            return false;
        }
    }

    String castsTheAnswer(Map<K, Object> raw, K key) {
        try {
            return (String) raw.get(key);
        } catch (ClassCastException e) { // swallowed
            return null;
        }
    }

    boolean works(K key) {
        try {
            return store.load(key);
        } catch (ClassCastException e) { // swallowed
            return false;
        }
    }

    boolean wraps(K key) {
        try {
            return check(backing.get(key));
        } catch (ClassCastException e) { // swallowed
            return false;
        }
    }

    boolean answersYes(Object key) {
        try {
            return members.contains(key);
        } catch (ClassCastException e) { // swallowed
            return true;
        }
    }

    void drops(Object key) {
        try {
            members.remove(key);
        } catch (ClassCastException e) { // swallowed
            log(e);
        }
    }

    String castsThroughALocal(Object key) {
        try {
            Object raw = backing.get(key);
            return (String) raw;
        } catch (ClassCastException e) { // swallowed
            return null;
        }
    }

    Object asksAFuture(java.util.concurrent.Future<String> future) throws Exception {
        try {
            return future.get();
        } catch (ClassCastException e) { // swallowed
            return null;
        }
    }

    boolean nullCheckBesideARethrow(Object key) {
        try {
            return backing.containsKey(key);
        } catch (ClassCastException e) {
            throw e;
        } catch (NullPointerException e) { // swallowed
            return false;
        }
    }

    void logsBeforeThrowing(Object key) {
        try {
            store.load(key);
        } catch (RuntimeException e) {
            LOG.warn("load failed", e);
        }
        throw new IllegalStateException("not loaded");
    }

    void logsAndGoesOn(Object key) {
        try {
            store.load(key);
        } catch (RuntimeException e) { // swallowed
            LOG.warn("load failed", e);
        }
        store.load(key);
    }

    private boolean check(String value) {
        return value != null;
    }

    private void log(Exception e) {
        e.printStackTrace();
    }

    @Override
    public Iterator<K> iterator() {
        return members.iterator();
    }

    @Override
    public int size() {
        return members.size();
    }

    interface Store {
        boolean load(Object key);
    }
}
