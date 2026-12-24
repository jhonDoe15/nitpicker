package quiet;

import java.util.List;
import java.util.function.LongFunction;

/** Callbacks a helper runs: classes that query, next to lambdas and method references that do or do not. */
public class Callbacks {
    interface Action {
        void go(long id);
    }

    interface Query {
        Object go(long id);
    }

    static class StoredAction implements Action {
        private final NoteRepository notes;

        StoredAction(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public void go(long id) {
            notes.findById(id);
        }
    }

    static class StoredQuery implements Query {
        private final NoteRepository notes;

        StoredQuery(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public Object go(long id) {
            return notes.findById(id);
        }
    }

    static void run(Action action, long id) {
        action.go(id);
    }

    static Object ask(Query query, long id) {
        return query.go(id);
    }

    public void printEach(List<Note> all) {
        for (Note note : all) {
            run(id -> System.out.println(id), note.id);
        }
    }

    public void printEachByReference(List<Note> all) {
        for (Note note : all) {
            run(System.out::println, note.id);
        }
    }

    public Object askOnce(NoteRepository notes, long wanted) {
        return List.of(ask(id -> notes.findById(id), wanted), ask(notes::findById, wanted));
    }

    public void askEach(Query query, List<Note> all) {
        for (Note note : all) {
            ask(query, note.id);
        }
    }

    static Query logged(Query inner) {
        return id -> {
            System.out.println(id);
            return inner.go(id);
        };
    }

    static Query loggedByHelper(Query inner) {
        return id -> ask(inner, id);
    }

    static Query adapted(LongFunction<Object> source) {
        return source::apply;
    }

    static Query unwrapped(LongFunction<Object> source) {
        return id -> source.apply(id);
    }

    static Query handled(Handler handler) {
        return handler::handle;
    }

    static class Handler {
        Object handle(long id) {
            return id;
        }
    }

    static class StoredHandler extends Handler {
        private NoteRepository notes;

        @Override
        Object handle(long id) {
            return notes.findById(id);
        }
    }

    interface Pages {
        List<Note> page(int number);
    }

    static class StoredPages implements Pages {
        private NoteRepository notes;

        @Override
        public List<Note> page(int number) {
            return (List<Note>) notes.findAll();
        }
    }

    static Pages none() {
        return number -> List.of();
    }

    public void drainPages(Pages pages, NoteRepository notes) {
        int number = 0;
        while (true) {
            List<Note> page = pages.page(number++);
            if (page.isEmpty()) {
                break;
            }
            notes.findById(page.get(0).id);
        }
    }
}
