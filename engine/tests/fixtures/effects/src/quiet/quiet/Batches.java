package quiet;

import jakarta.persistence.EntityManager;
import jakarta.persistence.Query;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Loops that are already the batching, next to the loops over items that are not. */
public class Batches {
    private static final List<String> TABLES = List.of("drafts", "archive", "trash");
    private static final String[] KINDS = {"daily", "weekly"};
    private static final List<String> FILLED = new ArrayList<>();
    private static final List<String> EITHER;
    private static final String[] SIZED = new String[Integer.getInteger("tables", 2)];
    private static final List<String> SPREAD = List.of(names());
    private static final List<String> NAMED = Names.of("drafts", "archive");

    static {
        if (Boolean.getBoolean("archive")) {
            EITHER = List.of("archive");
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
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    public void eachKind() {
        for (String kind : KINDS) {
            em.createNativeQuery("delete from report_" + kind).executeUpdate();
        }
    }

    public void eachTableStream() {
        TABLES.forEach(table -> em.createNativeQuery("delete from " + table).executeUpdate());
    }

    public void eachFilled() {
        for (String table : FILLED) {
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    public void eachEither() {
        for (String table : EITHER) {
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    public void eachSized() {
        for (String table : SIZED) {
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    public void eachSpread() {
        for (String table : SPREAD) {
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    public void eachNamed() {
        for (String table : NAMED) {
            em.createNativeQuery("delete from " + table).executeUpdate();
        }
    }

    private static String[] names() {
        return System.getProperty("tables", "drafts").split(",");
    }

    public void eachSlice(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            Query query = em.createNativeQuery("select * from note where id in (:ids)");
            query.setParameter("ids", ids.subList(from, Math.min(from + 500, ids.size())));
            query.getResultList();
        }
    }

    public void eachSliceRow(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            List<Long> slice = ids.subList(from, Math.min(from + 500, ids.size()));
            Query insert = em.createNativeQuery("insert into seen values (?1), (?2)");
            for (int at = 0; at < slice.size(); at++) {
                insert.setParameter(at + 1, slice.get(at));
            }
            insert.executeUpdate();
        }
    }

    public void eachUserWithDefaults(List<Long> users, List<Long> defaults) {
        for (Long user : users) {
            Query query = em.createNativeQuery("select * from note where owner = :user and id in (:ids)");
            query.setParameter("ids", defaults.subList(0, Math.min(3, defaults.size())));
            query.setParameter("user", user);
            query.getResultList();
        }
    }

    public void eachLine(List<String> lines) {
        for (int at = 0; at < lines.size(); at++) {
            Query query = em.createNativeQuery("select * from note where id = :id");
            query.setParameter("id", lines.get(at).split(",")[0]);
            query.getResultList();
        }
    }

    public void eachId(List<Long> ids) {
        for (Long id : ids) {
            Query query = em.createNativeQuery("select * from note where id = :id");
            query.setParameter("id", id);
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
        Query query = em.createNativeQuery("select * from note where id > :after limit " + size);
        query.setParameter("after", after);
        return (List<Note>) query.getResultList();
    }

    void fetch(String kind, List<Long> ids) {
        em.createNativeQuery("select * from " + kind).setParameter("ids", ids).getResultList();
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
