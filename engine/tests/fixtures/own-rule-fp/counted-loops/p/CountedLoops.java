package p;

import java.util.Iterator;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Pageable;

interface Task {
    Long id();
}

interface OwnerRepository {
    List<String> findAll(Pageable page);

    List<String> findByOwner(String owner, Pageable page);

    Task claimNext();

    void complete(Long id);

    boolean isDone(Long id);

    List<String> search(Filter filter, Pageable page);
}

class Filter {
    void setOwner(String owner) {
    }
}

interface Tenant {
    OwnerRepository repository();
}

class CountedPages {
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
            repository.findAll(PageRequest.of(page, 1)); // loud
        }
    }

    void sizeNotShown(int pages, int size) {
        for (int page = 0; page < pages; page++) {
            repository.findAll(PageRequest.of(page, size)); // loud
        }
    }

    void numberAlsoPicksAnOwner(List<String> owners) {
        for (int page = 0; page < owners.size(); page++) {
            repository.findByOwner(owners.get(page), PageRequest.of(page, 500)); // loud
        }
    }

    void numberAlsoPicksThroughALocal(List<String> owners) {
        for (int page = 0; page < owners.size(); page++) {
            String owner = owners.get(page);
            repository.findByOwner(owner, PageRequest.of(page, 500)); // loud
        }
    }

    void anotherOwnerEachPass(Iterator<String> owners, int pages) {
        for (int page = 0; page < pages; page++) {
            repository.findByOwner(owners.next(), PageRequest.of(page, 500)); // loud
        }
    }

    void pagesOfEachOwner(List<String> owners, int pages) {
        for (String owner : owners) {
            for (int page = 0; page < pages; page++) {
                repository.findByOwner(owner, PageRequest.of(page, 500)); // loud
            }
        }
    }

    void countMovedByTheLoop(int pages) {
        for (int page = 0; page < pages; page++) {
            repository.findAll(PageRequest.of(page, 500)); // loud
            pages--;
        }
    }
}

class WorkerStops implements Runnable {
    private volatile boolean stopped;
    private OwnerRepository repository;

    void stop() {
        stopped = true;
    }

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

class WorkerBreaks implements Runnable {
    private volatile boolean running;
    private OwnerRepository repository;

    void stop() {
        running = false;
    }

    @Override
    public void run() {
        for (;;) {
            if (!running) break;
            Task task = repository.claimNext();
            repository.complete(task.id());
        }
    }
}

class WorkerInterrupted implements Runnable {
    private OwnerRepository repository;

    @Override
    public void run() {
        while (true) {
            if (Thread.currentThread().isInterrupted()) return;
            repository.claimNext();
        }
    }
}

class WorkerWithAnotherExit implements Runnable {
    private volatile boolean stopped;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    @Override
    public void run() {
        while (true) {
            if (stopped) return;
            if (!ids.hasNext()) return;
            repository.complete(ids.next()); // loud
        }
    }
}

class WorkerExitingOnAResult implements Runnable {
    private OwnerRepository repository;

    @Override
    public void run() {
        Long id = 1L;
        while (true) {
            if (id > 100) return;
            repository.complete(id++); // loud
        }
    }
}

class NotAWorker {
    private volatile boolean stopped;
    private OwnerRepository repository;

    void drain() {
        while (true) {
            if (stopped) return;
            repository.claimNext(); // loud
        }
    }
}

class ChangedPages {
    private OwnerRepository repository;
    private String current;
    private Iterator<String> names;

    void advance() {
        current = names.next();
    }

    void filterChangedInPlace(Filter filter, Iterator<String> owners, int pages) {
        for (int page = 0; page < pages; page++) {
            filter.setOwner(owners.next());
            repository.search(filter, PageRequest.of(page, 500)); // loud
        }
    }

    void fieldWrittenByAHelper(int pages) {
        for (int page = 0; page < pages; page++) {
            advance();
            repository.findByOwner(current, PageRequest.of(page, 500)); // loud
        }
    }

    void anotherRepositoryEachPass(Iterator<Tenant> tenants, int pages) {
        for (int page = 0; page < pages; page++) {
            tenants.next().repository().findAll(PageRequest.of(page, 500));
        }
    }

    void anotherRepositoryThroughALocal(Iterator<Tenant> tenants, int pages) {
        for (int page = 0; page < pages; page++) {
            OwnerRepository other = tenants.next().repository();
            other.findAll(PageRequest.of(page, 500)); // loud
        }
    }

    void ownerMovedByTheHeader(Iterator<String> owners, String owner, int pages) {
        for (int page = 0; page < pages; page++, owner = owners.next()) {
            repository.findByOwner(owner, PageRequest.of(page, 500)); // loud
        }
    }

    void samePagePerOwner(List<String> owners, int pages) {
        for (int page = 0; page < pages; page++) {
            for (String owner : owners) {
                repository.findAll(PageRequest.of(page, 500)); // loud
            }
        }
    }

    void samePageWhileOwnersLast(Iterator<String> owners, int pages) {
        for (int page = 0; page < pages; page++) {
            while (owners.hasNext()) {
                owners.next();
                repository.findAll(PageRequest.of(page, 500)); // loud
            }
        }
    }
}

class WorkerSettingItsAtomicFlag implements Runnable {
    private final AtomicBoolean done = new AtomicBoolean();
    private OwnerRepository repository;
    private Iterator<Long> ids;

    @Override
    public void run() {
        while (true) {
            if (done.get()) return;
            repository.complete(ids.next()); // loud
            done.set(!ids.hasNext());
        }
    }
}

class WorkerSettingItsFlagInAHelper implements Runnable {
    private volatile boolean done;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    void step() {
        done = !ids.hasNext();
    }

    @Override
    public void run() {
        while (true) {
            if (done) return;
            repository.complete(ids.next()); // loud
            step();
        }
    }
}

class WorkerWithAFlagNobodySets implements Runnable {
    private boolean never;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    @Override
    public void run() {
        while (true) {
            if (never) return;
            repository.complete(ids.next()); // loud
        }
    }
}

class WorkerThrowingWhenDone implements Runnable {
    private volatile boolean done;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    void stop() {
        done = true;
    }

    @Override
    public void run() {
        while (true) {
            if (done) return;
            if (!ids.hasNext()) throw new IllegalStateException();
            repository.complete(ids.next()); // loud
        }
    }
}

class OuterWithAnAnonymousWorker {
    private volatile boolean outerDone;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    void outerStep() {
        outerDone = !ids.hasNext();
    }

    Runnable worker() {
        return new Runnable() {
            @Override
            public void run() {
                while (true) {
                    if (outerDone) return;
                    repository.complete(ids.next()); // loud
                    outerStep();
                }
            }
        };
    }
}

class OuterWithAnInnerWorker {
    private volatile boolean outerDone;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    void outerStep() {
        outerDone = !ids.hasNext();
    }

    class Worker implements Runnable {
        @Override
        public void run() {
            while (true) {
                if (outerDone) return;
                repository.complete(ids.next()); // loud
                OuterWithAnInnerWorker.this.outerStep();
            }
        }
    }
}

class OuterWithAFlagNobodySets {
    private boolean never;
    private OwnerRepository repository;
    private Iterator<Long> ids;

    class Worker implements Runnable {
        @Override
        public void run() {
            while (true) {
                if (never) return;
                repository.complete(ids.next()); // loud
            }
        }
    }
}

class OuterThatStopsItsWorker {
    private volatile boolean outerDone;
    private OwnerRepository repository;

    void stop() {
        outerDone = true;
    }

    class Worker implements Runnable {
        @Override
        public void run() {
            while (true) {
                if (outerDone) return;
                repository.claimNext();
            }
        }
    }
}
