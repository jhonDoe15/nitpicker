package quiet;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.atomic.AtomicBoolean;

/** A worker's loop that runs until it is told to stop is the worker's life, not a loop over items. */
public class Pollers implements Runnable {
    private final NoteRepository notes;
    private final BlockingQueue<Long> queue;
    private volatile boolean running = true;

    public Pollers(NoteRepository notes, BlockingQueue<Long> queue) {
        this.notes = notes;
        this.queue = queue;
    }

    @Override
    public void run() {
        while (running) {
            try {
                notes.findById(queue.take());
            } catch (InterruptedException stopped) {
                Thread.currentThread().interrupt();
                return;
            }
        }
    }

    public void drain() {
        while (running) {
            notes.findById(queue.remove());
        }
    }

    public static class Watcher implements Runnable {
        private final NoteRepository notes;
        private final ExecutorService executor;

        public Watcher(NoteRepository notes, ExecutorService executor) {
            this.notes = notes;
            this.executor = executor;
        }

        @Override
        public void run() {
            while (!executor.isShutdown()) {
                notes.findById(42L);
            }
        }
    }

    public static class Spinner implements Runnable {
        private final NoteRepository notes;
        private final BlockingQueue<Long> queue;

        public Spinner(NoteRepository notes, BlockingQueue<Long> queue) {
            this.notes = notes;
            this.queue = queue;
        }

        @Override
        public void run() {
            while (true) {
                notes.findById(queue.remove());
            }
        }
    }

    public static class Batcher implements Runnable {
        private final NoteRepository notes;
        private final BlockingQueue<Long> queue;
        private final AtomicBoolean open = new AtomicBoolean(true);

        public Batcher(NoteRepository notes, BlockingQueue<Long> queue) {
            this.notes = notes;
            this.queue = queue;
        }

        @Override
        public void run() {
            while (!Thread.currentThread().isInterrupted() && open.get()) {
                List<Long> batch = new ArrayList<>();
                queue.drainTo(batch);
                for (Long id : batch) {
                    notes.findById(id);
                }
            }
        }
    }

    public static class Counter implements Runnable {
        private final NoteRepository notes;

        public Counter(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public void run() {
            for (long left = 10; left > 0; left--) {
                notes.findById(left);
            }
        }
    }

    public static class Reader implements Runnable {
        private final NoteRepository notes;
        private boolean done;
        private long at;

        public Reader(NoteRepository notes) {
            this.notes = notes;
        }

        @Override
        public void run() {
            while (!done) {
                notes.findById(at++);
                done = at >= 10;
            }
        }
    }

    public static class Paged implements Runnable {
        private final NoteRepository notes;
        private final Pages pages;

        public Paged(NoteRepository notes, Pages pages) {
            this.notes = notes;
            this.pages = pages;
        }

        @Override
        public void run() {
            while (!pages.isClosed()) {
                notes.findById(pages.next());
            }
        }
    }

    public interface Pages {
        boolean isClosed();

        long next();
    }
}
