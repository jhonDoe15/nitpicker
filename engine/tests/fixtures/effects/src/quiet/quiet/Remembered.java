package quiet;

import jakarta.persistence.EntityManager;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

/**
 * A lookup run only for a key a map does not hold yet, then put under that key, runs once per distinct key; a map
 * group or entry value passed whole from a stream over the entries is one call per group; the entries of a fixed
 * map are a fixed set. A lookup put under another key, through a map made again for each item, or per entry's own
 * item still counts.
 */
public class Remembered {
    private static final Map<String, String> SHELVES = Map.of("drafts", "d", "trash", "t");
    private static final List<List<Long>> BATCHES = List.of(List.of(1L, 2L), List.of(3L));
    private final NoteRepository notes;
    private final EntityManager em;

    public Remembered(NoteRepository notes, EntityManager em) {
        this.notes = notes;
        this.em = em;
    }

    List<?> fetch(String kind, List<Long> ids) {
        return em.createNativeQuery("select * from " + kind).setParameter("sought", ids).getResultList();
    }

    public void rememberEach(List<Note> all) {
        Map<Long, Note> seen = new HashMap<>();
        for (Note note : all) {
            if (!seen.containsKey(note.id)) {
                seen.put(note.id, notes.findById(note.id));
            }
        }
    }

    public void rememberOtherKey(List<Note> all) {
        Map<Long, Note> seen = new HashMap<>();
        for (Note note : all) {
            if (!seen.containsKey(note.id)) {
                seen.put(note.id + 1, notes.findById(note.id));
            }
        }
    }

    public void computeEach(List<Note> all) {
        Map<Long, Note> seen = new HashMap<>();
        for (Note note : all) {
            seen.computeIfAbsent(note.id, notes::findById);
        }
    }

    public void computeLambdaEach(List<Note> all) {
        Map<Long, Note> seen = new HashMap<>();
        for (Note note : all) {
            seen.computeIfAbsent(note.id, id -> notes.findById(id));
        }
    }

    public void freshMapEach(List<Note> all) {
        for (Note note : all) {
            Map<Long, Note> seen = new HashMap<>();
            seen.computeIfAbsent(note.id, notes::findById);
        }
    }

    public void freshCheckEach(List<Note> all) {
        for (Note note : all) {
            Map<Long, Note> seen = new HashMap<>();
            if (!seen.containsKey(note.id)) {
                seen.put(note.id, notes.findById(note.id));
            }
        }
    }

    Note lookupOnce(long id) {
        Map<Long, Note> seen = new HashMap<>();
        return seen.computeIfAbsent(id, notes::findById);
    }

    public void helperMapEach(List<Note> all) {
        for (Note note : all) {
            lookupOnce(note.id);
        }
    }

    public void nextKeyEach(Iterator<Note> all) {
        Map<Long, Note> seen = new HashMap<>();
        while (all.hasNext()) {
            if (!seen.containsKey(all.next().id)) {
                seen.put(all.next().id, notes.findById(1L));
            }
        }
    }

    public List<?> groupsByStream(List<Note> all) {
        Map<String, List<Long>> byText = all.stream()
            .collect(Collectors.groupingBy(note -> note.text, Collectors.mapping(note -> note.id, Collectors.toList())));
        return byText.entrySet().stream().flatMap(entry -> fetch(entry.getKey(), entry.getValue()).stream()).toList();
    }

    public void groupItemsByStream(Map<String, List<Note>> byText) {
        byText.entrySet().stream().forEach(entry -> entry.getValue().forEach(note -> notes.findById(note.id)));
    }

    public void eachShelfEntry() {
        for (Map.Entry<String, String> shelf : SHELVES.entrySet()) {
            notes.findById((long) shelf.getKey().length());
        }
    }

    public void nestedFixedEach() {
        for (List<Long> batch : BATCHES) {
            for (Long id : batch) {
                notes.findById(id);
            }
        }
    }

    public int eligibleEach(SiteRepository repository, List<String> interfaces, List<Note> all) {
        int count = 0;
        for (Note note : all) {
            if (repository.eligible(interfaces, note.text)) {
                count++;
            }
        }
        return count;
    }

    public int onDiskEach(SiteRepository repository, List<Note> all) {
        int count = 0;
        for (Note note : all) {
            if (repository.onDisk(note.text)) {
                count++;
            }
        }
        return count;
    }

    public int knownEach(SiteRepository repository, List<Note> all) {
        int count = 0;
        for (Note note : all) {
            if (repository.known(note.id)) {
                count++;
            }
        }
        return count;
    }

    public int storedEach(SiteRepository repository, List<Note> all) {
        int count = 0;
        for (Note note : all) {
            if (repository.stored(note.id)) {
                count++;
            }
        }
        return count;
    }
}
