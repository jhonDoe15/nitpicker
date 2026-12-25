package quiet;

import java.util.Iterator;
import java.util.List;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Pageable;
import org.springframework.data.repository.Repository;

/** A walk over counted pages is one query per page, and a worker that stops from its body is no loop per item. */
public class CountedLoops {
    public interface Task {
        Long id();
    }

    public interface OwnerRepository extends Repository<Note, Long> {
        List<String> findAll(Pageable page);

        List<String> findByOwner(String owner, Pageable page);

        Task claimNext();

        void complete(Long id);

        boolean isDone(Long id);
    }

    public static class CountedPages {
        private static final int SIZE = 500;
        private OwnerRepository repository;

        void pagesUpToAKnownCount(int pages) {
            for (int page = 0; page < pages; page++) {
                repository.findAll(PageRequest.of(page, 500));
            }
        }

        void pagesOfAConstantSize(String owner, int pages) {
            for (int page = 0; page < pages; ++page) {
                repository.findByOwner(owner, PageRequest.of(page, SIZE));
            }
        }

        void pageHeldInALocal(int pages) {
            for (int page = 0; page < pages; page++) {
                Pageable next = PageRequest.of(page, SIZE);
                repository.findAll(next);
            }
        }

        void pageRaisedOnASizedRequest(int pages) {
            for (int page = 0; page < pages; page++) {
                repository.findAll(PageRequest.ofSize(500).withPage(page));
            }
        }

        void onePerPage(int pages) {
            for (int page = 0; page < pages; page++) {
                repository.findAll(PageRequest.of(page, 1));
            }
        }

        void sizeNotShown(int pages, int size) {
            for (int page = 0; page < pages; page++) {
                repository.findAll(PageRequest.of(page, size));
            }
        }

        void numberAlsoPicksAnOwner(List<String> owners) {
            for (int page = 0; page < owners.size(); page++) {
                repository.findByOwner(owners.get(page), PageRequest.of(page, 500));
            }
        }

        void numberAlsoPicksThroughALocal(List<String> owners) {
            for (int page = 0; page < owners.size(); page++) {
                String owner = owners.get(page);
                repository.findByOwner(owner, PageRequest.of(page, 500));
            }
        }

        void anotherOwnerEachPass(Iterator<String> owners, int pages) {
            for (int page = 0; page < pages; page++) {
                repository.findByOwner(owners.next(), PageRequest.of(page, 500));
            }
        }

        void pagesOfEachOwner(List<String> owners, int pages) {
            for (String owner : owners) {
                for (int page = 0; page < pages; page++) {
                    repository.findByOwner(owner, PageRequest.of(page, 500));
                }
            }
        }

        void countMovedByTheLoop(int pages) {
            for (int page = 0; page < pages; page++) {
                repository.findAll(PageRequest.of(page, 500));
                pages--;
            }
        }
    }

    public static class WorkerStops implements Runnable {
        private volatile boolean stopped;
        private OwnerRepository repository;

        @Override
        public void run() {
            while (true) {
                if (stopped) {
                    return;
                }
                repository.claimNext();
            }
        }
    }

    public static class WorkerBreaks implements Runnable {
        private volatile boolean running;
        private OwnerRepository repository;

        @Override
        public void run() {
            for (;;) {
                if (!running) break;
                Task task = repository.claimNext();
                repository.complete(task.id());
            }
        }
    }

    public static class WorkerInterrupted implements Runnable {
        private OwnerRepository repository;

        @Override
        public void run() {
            while (true) {
                if (Thread.currentThread().isInterrupted()) return;
                repository.claimNext();
            }
        }
    }

    public static class WorkerWithAnotherExit implements Runnable {
        private volatile boolean stopped;
        private OwnerRepository repository;
        private Iterator<Long> ids;

        @Override
        public void run() {
            while (true) {
                if (stopped) return;
                if (!ids.hasNext()) return;
                repository.complete(ids.next());
            }
        }
    }

    public static class WorkerExitingOnAResult implements Runnable {
        private OwnerRepository repository;

        @Override
        public void run() {
            Long id = 1L;
            while (true) {
                if (id > 100) return;
                repository.complete(id++);
            }
        }
    }

    public static class NotAWorker {
        private volatile boolean stopped;
        private OwnerRepository repository;

        void drain() {
            while (true) {
                if (stopped) return;
                repository.claimNext();
            }
        }
    }
}
