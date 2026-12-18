package demo;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.atomic.AtomicBoolean;

class Workers implements Runnable {
    private final NoteRepository repository;
    private final BlockingQueue<Long> queue;
    private final ExecutorService executor;
    private final AtomicBoolean open = new AtomicBoolean(true);
    private volatile boolean running = true;

    Workers(NoteRepository repository, BlockingQueue<Long> queue, ExecutorService executor) {
        this.repository = repository;
        this.queue = queue;
        this.executor = executor;
    }

    @Override
    public void run() {
        while (running && !Thread.currentThread().isInterrupted()) {
            repository.findById(queue.poll());
        }
    }

    void start() {
        executor.submit(() -> {
            while (!executor.isShutdown()) {
                repository.findById(queue.poll());
            }
        });
        new Thread(() -> {
            do {
                repository.findById(queue.poll());
            } while (open.get());
        }).start();
        executor.execute(() -> {
            for (;;) {
                List<Long> batch = new ArrayList<>();
                queue.drainTo(batch);
                for (Long id : batch) {
                    repository.findById(id);
                }
            }
        });
    }

    void drain() {
        while (this.running) {
            repository.findById(queue.poll());
        }
    }

    void startLocal() {
        executor.submit(() -> {
            while (running) {
                repository.findById(queue.poll());
                running = !queue.isEmpty();
            }
        });
        executor.submit(() -> {
            while (running) {
                Long id = queue.poll();
                if (id == null) {
                    break;
                }
                repository.findById(id);
            }
        });
    }
}

interface NoteRepository {
    Object findById(Long id);
}
