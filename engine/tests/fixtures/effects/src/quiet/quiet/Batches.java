package quiet;

import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;

/** Loops that are already the batching, next to the loops over items that are not. */
public class Batches {
    private static final List<String> TABLES = List.of("drafts", "shelf", "trash");
    private static final String[] KINDS = {"daily", "weekly"};
    private static final String[] COLUMNS = {"tagged", "pinned"};
    private static final int[] BUCKETS = new int[4096];
    private static final Map<String, String> SHELVES = Map.of("drafts", "d", "trash", "t");
    private static final List<String> FILLED = new ArrayList<>();
    private static final List<String> EITHER;
    private static final String[] SIZED = new String[Integer.getInteger("tables", 2)];
    private static final List<String> SPREAD = List.of(names());
    private static final List<String> NAMED = Names.of("drafts", "shelf");

    static {
        if (Boolean.getBoolean("shelf")) {
            EITHER = List.of("shelf");
        } else {
            EITHER = new ArrayList<>();
        }
    }
    private final EntityManager em;
    private final NoteRepository notes;

    public Batches(EntityManager em, NoteRepository notes) {
        this.em = em;
        this.notes = notes;
    }

    public void eachTable() {
        for (String table : TABLES) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    public void eachKind() {
        for (String kind : KINDS) {
            em.createNativeQuery("purge bin_" + kind).executeUpdate();
        }
    }

    public void drain(Deque<Note> queue) {
        while (!queue.isEmpty()) {
            Note note = queue.poll();
            em.createNativeQuery("update note set " + COLUMNS[0] + " = 1 where id = " + note.id).executeUpdate();
        }
    }

    public void eachRowNamed(List<Long> rows) {
        for (int at = 0; at < rows.size(); at++) {
            em.createNativeQuery("poke " + TABLES.get(0) + " set pinned = 1 where row = " + at).executeUpdate();
        }
    }

    public void eachShelfName() {
        for (String shelf : SHELVES.keySet()) {
            em.createNativeQuery("purge " + shelf).executeUpdate();
        }
    }

    public void eachShelfEntry() {
        for (Map.Entry<String, String> shelf : SHELVES.entrySet()) {
            em.createNativeQuery("purge " + shelf.getKey()).executeUpdate();
        }
    }

    public void eachBucket() {
        for (int pail : BUCKETS) {
            em.createNativeQuery("select count(*) from note where pail = " + pail).getResultList();
        }
    }

    public void eachTableStream() {
        TABLES.forEach(table -> em.createNativeQuery("purge " + table).executeUpdate());
    }

    public void eachFilled() {
        for (String table : FILLED) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    public void eachEither() {
        for (String table : EITHER) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    public void eachSized() {
        for (String table : SIZED) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    public void eachSpread() {
        for (String table : SPREAD) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    public void eachNamed() {
        for (String table : NAMED) {
            em.createNativeQuery("purge " + table).executeUpdate();
        }
    }

    private static String[] names() {
        return System.getProperty("tables", "drafts").split(",");
    }

    public void eachSlice(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            Query query = em.createNativeQuery("select * from note where id in (:sought)");
            query.setParameter("sought", ids.subList(from, Math.min(from + 500, ids.size())));
            query.getResultList();
        }
    }

    public void eachSliceRow(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            List<Long> slice = ids.subList(from, Math.min(from + 500, ids.size()));
            Query insert = em.createNativeQuery("insert into glimpses values (?1), (?2)");
            for (int at = 0; at < slice.size(); at++) {
                insert.setParameter(at + 1, slice.get(at));
            }
            insert.executeUpdate();
        }
    }

    public void eachUserWithDefaults(List<Long> users, List<Long> defaults) {
        for (Long user : users) {
            Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
            query.setParameter("sought", defaults.subList(0, Math.min(3, defaults.size())));
            query.setParameter("steward", user);
            query.getResultList();
        }
    }

    public void eachLine(List<String> lines) {
        for (int at = 0; at < lines.size(); at++) {
            Query query = em.createNativeQuery("select * from note where id = :pick");
            query.setParameter("pick", lines.get(at).split(",")[0]);
            query.getResultList();
        }
    }

    public void eachTenantSliced(List<Long> tenants, List<Long> ids) {
        for (Long tenant : tenants) {
            for (int from = 0; from < ids.size(); from += 500) {
                Query query = em.createNativeQuery("select * from note where owner = :steward and id in (:sought)");
                query.setParameter("steward", tenant);
                query.setParameter("sought", ids.subList(from, Math.min(from + 500, ids.size())));
                query.getResultList();
            }
        }
    }

    public void eachIdOfSlice(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            List<Long> slice = ids.subList(from, Math.min(from + 500, ids.size()));
            Query query = em.createNativeQuery("select * from note where id = :pick");
            for (Long id : slice) {
                query.setParameter("pick", id);
                query.getResultList();
            }
        }
    }

    public void eachId(List<Long> ids) {
        for (Long id : ids) {
            Query query = em.createNativeQuery("select * from note where id = :pick");
            query.setParameter("pick", id);
            query.getResultList();
        }
    }

    public void eachGroup(Map<String, List<Note>> byKind) {
        byKind.forEach((kind, group) -> notes.saveAll(group.stream().filter(note -> note.text != null).toList()));
        for (Map.Entry<String, List<Note>> entry : byKind.entrySet()) {
            fetch(entry.getKey(), entry.getValue().stream().map(note -> note.id).toList());
        }
    }

    public void eachNoteOwnIds(List<Holder> holders) {
        for (Holder holder : holders) {
            fetch("note", holder.ids.stream().map(id -> id + 1).toList());
        }
    }

    public void pagesByCursor(int size) {
        Long last = null;
        List<Note> page;
        do {
            page = page(last, size);
            if (!page.isEmpty()) {
                last = page.get(page.size() - 1).id;
            }
        } while (!page.isEmpty());
    }

    public void pagesPerNote(List<Note> all) {
        for (Note note : all) {
            if (page(note.id, 10).isEmpty()) {
                break;
            }
        }
    }

    public void savesChained(List<Note> all, Note first) {
        Note last = first;
        for (Note note : all) {
            last.text = note.text;
            last = notes.save(last);
        }
    }

    public void pagesWithoutCursor(int size, int rounds) {
        Long last = 0L;
        for (int round = 0; round < rounds; round++) {
            page(last, size);
            last = last + size;
        }
    }

    List<Note> page(Long after, int size) {
        Query query = em.createNativeQuery("select * from note where id > :beyond limit " + size);
        query.setParameter("beyond", after);
        return (List<Note>) query.getResultList();
    }

    void fetch(String kind, List<Long> ids) {
        em.createNativeQuery("select * from " + kind).setParameter("sought", ids).getResultList();
    }

    /** A factory named like `List.of` that is not one. */
    public static class Names {
        static List<String> of(String... names) {
            List<String> all = new ArrayList<>(List.of(names));
            all.addAll(List.of(System.getProperty("more", "").split(",")));
            return all;
        }
    }

    /** Something that keeps its own list of ids. */
    public static class Holder {
        public List<Long> ids;
    }
}
