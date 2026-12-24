package quiet;

import java.util.List;
import java.util.function.Supplier;

/**
 * Checks that only read memory, with subclasses that query in their place. Whether a call per item is I/O depends on
 * whether the class the call names is ever the one that runs.
 */
public class Branches {
    /** Nothing makes one, and every subclass queries. */
    public static class Unmade {
        public boolean open(long id) {
            return id > 0;
        }

        public boolean shut(long id) {
            return id < 0;
        }
    }

    public static class Queried extends Unmade {
        private final NoteRepository notes;

        public Queried(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public boolean open(long id) {
            return notes.findById(id) != null;
        }

        @Override
        public boolean shut(long id) {
            return notes.findById(id) == null;
        }

        public int plainEach(List<Note> all) {
            int count = 0;
            for (Note note : all) {
                if (super.open(note.id)) {
                    count++;
                }
            }
            return count;
        }
    }

    /** A second subclass of the first check that keeps to memory for one of the two methods. */
    public static class Halfway extends Queried {
        public Halfway(NoteRepository notes) {
            super(notes);
        }

        @Override
        public boolean shut(long id) {
            return id == 0;
        }
    }

    public static class Made {
        public boolean open(long id) {
            return id > 0;
        }
    }

    public static class Referenced {
        public boolean open(long id) {
            return id > 0;
        }
    }

    public static class MadeQueried extends Made {
        private final NoteRepository notes;

        public MadeQueried(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public boolean open(long id) {
            return notes.findById(id) != null;
        }
    }

    public static class ReferencedQueried extends Referenced {
        private final NoteRepository notes;

        public ReferencedQueried(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public boolean open(long id) {
            return notes.findById(id) != null;
        }
    }

    @Deprecated
    public static class Marked {
        public boolean open(long id) {
            return id > 0;
        }
    }

    public static class MarkedQueried extends Marked {
        private final NoteRepository notes;

        public MarkedQueried(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public boolean open(long id) {
            return notes.findById(id) != null;
        }
    }

    public static class Named {
        public boolean open(long id) {
            return id > 0;
        }
    }

    public static class NamedQueried extends Named {
        private final NoteRepository notes;

        public NamedQueried(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public boolean open(long id) {
            return notes.findById(id) != null;
        }
    }

    public Class<?> named() {
        return Named.class;
    }

    public void markedEach(Marked branch, List<Note> all) {
        for (Note note : all) {
            branch.open(note.id);
        }
    }

    public void namedEach(Named branch, List<Note> all) {
        for (Note note : all) {
            branch.open(note.id);
        }
    }

    public Made inMemory() {
        return new Made();
    }

    public Supplier<Referenced> later() {
        return Referenced::new;
    }

    public void unmadeEach(Unmade branch, List<Note> all) {
        for (Note note : all) {
            branch.open(note.id);
        }
    }

    public void halfwayEach(Unmade branch, List<Note> all) {
        for (Note note : all) {
            branch.shut(note.id);
        }
    }

    public void madeEach(Made branch, List<Note> all) {
        for (Note note : all) {
            branch.open(note.id);
        }
    }

    public void referencedEach(Referenced branch, List<Note> all) {
        for (Note note : all) {
            branch.open(note.id);
        }
    }
}
