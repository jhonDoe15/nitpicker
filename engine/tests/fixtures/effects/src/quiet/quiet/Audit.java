package quiet;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * A literal `null`, `true` or `false` that rules out the branch with the I/O, passed on through overloads, in methods
 * no subclass can replace; a method a subclass may override, or a parameter set again before the test, keeps it.
 */
public class Audit {
    private final NoteRepository notes;
    private final Map<Long, Note> memory;
    private final List<String> log = new ArrayList<>();

    public Audit(NoteRepository notes, Map<Long, Note> memory) {
        this.notes = notes;
        this.memory = memory;
    }

    private void record(Note note) {
        record(note, null);
    }

    private void record(Note note, Long author) {
        record(note, author, "note");
    }

    private void record(Note note, Long author, String kind) {
        if (author != null) {
            notes.findById(author);
        }
        log.add(kind + note.id);
    }

    private Note lookup(long id, boolean remembered) {
        return remembered ? memory.get(id) : notes.findById(id);
    }

    private void mention(Note note, Long author) {
        if (author == null) {
            log.add("faceless" + note.id);
            return;
        }
        notes.findById(author);
    }

    private Note recall(long id, boolean fresh) {
        if (!fresh) {
            return memory.get(id);
        }
        return notes.findById(id);
    }

    void noteAuthor(Note note, Long author) {
        if (author != null) {
            notes.findById(author);
        }
    }

    private void defaultAuthor(Note note, Long author) {
        if (author == null) {
            author = note.id;
        }
        if (author != null) {
            notes.findById(author);
        }
    }

    /** Looks the author up only when there is one; no subclass can change that. */
    public final void credit(Note note, Long author) {
        if (author != null) {
            notes.findById(author);
        }
    }

    public void creditedEach(List<Note> all) {
        for (Note note : all) {
            credit(note, null);
        }
    }

    public void overridableEach(List<Note> all) {
        for (Note note : all) {
            noteAuthor(note, null);
        }
    }

    public void defaultedEach(List<Note> all) {
        for (Note note : all) {
            defaultAuthor(note, null);
        }
    }

    public void unmentionedEach(List<Note> all) {
        for (Note note : all) {
            mention(note, null);
            recall(note.id, false);
        }
    }

    public void anonymousEach(List<Note> all) {
        for (Note note : all) {
            record(note);
        }
    }

    public void authoredEach(List<Note> all, Long author) {
        for (Note note : all) {
            record(note, author);
        }
    }

    public void maybeAuthoredEach(List<Note> all) {
        for (Note note : all) {
            Long author = null;
            if (note.text != null) {
                author = note.id;
            }
            record(note, author);
        }
    }

    public void rememberedEach(List<Long> ids) {
        for (long id : ids) {
            lookup(id, true);
        }
    }

    public void freshEach(List<Long> ids) {
        for (long id : ids) {
            lookup(id, false);
        }
    }

    /** Looks the author up whatever the caller passes. */
    public static class Strict extends Audit {
        public Strict(NoteRepository notes, Map<Long, Note> memory) {
            super(notes, memory);
        }

        @Override
        void noteAuthor(Note note, Long author) {
            super.noteAuthor(note, note.id);
        }
    }
}
