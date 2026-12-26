package quiet;

import jakarta.persistence.EntityManager;
import java.util.List;

/** A call that leaves its loop whenever it succeeds runs once; one the loop goes on after still runs per item. */
public class Attempts {
    private final EntityManager em;
    private final NoteRepository notes;

    public Attempts(EntityManager em, NoteRepository notes) {
        this.em = em;
        this.notes = notes;
    }

    public List<?> firstAnswer(List<String> mirrors) {
        for (String mirror : mirrors) {
            try {
                return em.createNativeQuery(mirror).getResultList();
            } catch (RuntimeException failed) {
                failed.printStackTrace();
            }
        }
        return List.of();
    }

    public List<?> stopOnSuccess(List<String> mirrors) {
        List<?> found = List.of();
        for (String mirror : mirrors) {
            try {
                found = em.createNativeQuery(mirror).getResultList();
                break;
            } catch (RuntimeException failed) {
                failed.printStackTrace();
            }
        }
        return found;
    }

    public void everyMirror(List<String> mirrors) {
        for (String mirror : mirrors) {
            try {
                em.createNativeQuery(mirror).getResultList();
            } catch (RuntimeException failed) {
                failed.printStackTrace();
            }
        }
    }

    public Note firstPresent(List<Note> all) {
        for (Note note : all) {
            Note found = notes.findById(note.id);
            if (found != null) {
                return found;
            }
        }
        return null;
    }

    public void onePerGroup(List<List<Note>> groups) {
        for (List<Note> group : groups) {
            for (Note note : group) {
                notes.findById(note.id);
                break;
            }
        }
    }

    public List<Note> mapped(List<Note> all) {
        return all.stream().map(note -> {
            return notes.findById(note.id);
        }).toList();
    }
}
