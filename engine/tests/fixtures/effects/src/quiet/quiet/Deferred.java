package quiet;

import com.google.common.cache.Cache;
import com.google.common.cache.CacheBuilder;
import com.google.common.cache.CacheLoader;
import com.google.common.cache.LoadingCache;
import java.util.List;
import java.util.function.Supplier;

/**
 * A function object kept for later (stored in a field, returned, handed to a setter or to a cache as its loader)
 * runs when something calls it, not where it is made; a function object run where it is made (also through the
 * field it was stored in, or by the setter it was handed to) still counts.
 */
public class Deferred {
    private final NoteRepository notes;
    private final LoadingCache<Long, Note> cache;
    private final Cache<Long, Note> plain = CacheBuilder.newBuilder().build();
    private LoadingCache<Long, Note> lazy;
    public Supplier<Note> pending;

    public Deferred(NoteRepository notes) {
        this.notes = notes;
        this.cache = CacheBuilder.newBuilder().build(new CacheLoader<Long, Note>() {
            @Override
            public Note load(Long id) {
                return notes.findById(id);
            }
        });
    }

    public static class Choice {
        Supplier<Note> choices;

        void setChoices(Supplier<Note> choices) {
            this.choices = choices;
        }

        void setAndRun(Supplier<Note> choices) {
            this.choices = choices;
            choices.get();
        }

        Note fire() {
            return choices.get();
        }
    }

    Note storedAndRun(Note note) {
        Choice choice = new Choice();
        choice.choices = () -> notes.findById(note.id);
        return choice.choices.get();
    }

    Note handedAndFired(Note note) {
        Choice choice = new Choice();
        choice.setChoices(() -> notes.findById(note.id));
        return choice.fire();
    }

    void handedToRunner(Note note) {
        new Choice().setAndRun(() -> notes.findById(note.id));
    }

    public void storedAndRunEach(List<Note> all) {
        for (Note note : all) {
            storedAndRun(note);
        }
    }

    public void handedAndFiredEach(List<Note> all) {
        for (Note note : all) {
            handedAndFired(note);
        }
    }

    public void handedToRunnerEach(List<Note> all) {
        for (Note note : all) {
            handedToRunner(note);
        }
    }

    Choice stored(Note note) {
        Choice choice = new Choice();
        choice.choices = () -> notes.findById(note.id);
        return choice;
    }

    Choice handed(Note note) {
        Choice choice = new Choice();
        choice.setChoices(() -> notes.findById(note.id));
        return choice;
    }

    Supplier<Note> returned(Note note) {
        return () -> notes.findById(note.id);
    }

    Note runNow(Note note) {
        Supplier<Note> now = () -> notes.findById(note.id);
        return now.get();
    }

    LoadingCache<Long, Note> lazyCache() {
        if (lazy == null) {
            lazy = CacheBuilder.newBuilder().build(new CacheLoader<Long, Note>() {
                @Override
                public Note load(Long id) {
                    return notes.findById(id);
                }
            });
        }
        return lazy;
    }

    public void storedEach(List<Note> all) {
        for (Note note : all) {
            stored(note);
        }
    }

    public void handedEach(List<Note> all) {
        for (Note note : all) {
            handed(note);
        }
    }

    public void returnedEach(List<Note> all) {
        for (Note note : all) {
            returned(note);
        }
    }

    public void runNowEach(List<Note> all) {
        for (Note note : all) {
            runNow(note);
        }
    }

    public void calledEach(List<Note> all) {
        for (Note note : all) {
            returned(note).get();
        }
    }

    public void cachedEach(List<Note> all) {
        for (Note note : all) {
            cache.getUnchecked(note.id);
        }
    }

    public void lazyCachedEach(List<Note> all) {
        for (Note note : all) {
            lazyCache().getUnchecked(note.id);
        }
    }

    public void loaderEach(List<Note> all) throws Exception {
        for (Note note : all) {
            plain.get(note.id, () -> notes.findById(note.id));
        }
    }
}
