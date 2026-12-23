package shop;

import org.springframework.transaction.annotation.Transactional;
import org.springframework.retry.annotation.Retryable;

class Indexer {
    @Retryable
    public void rebuild() {
        rebuild(true);
    }

    private void rebuild(boolean full) {}

    @Retryable
    public void index(String id) {}

    private void index(boolean full) {}

    private void index(int[] ids) {}

    void run(boolean full, String name) {
        index(true);
        index(full);
        index(false && full);
        index(new int[0]);
        index("a"); // reported
        index(name); // reported
        rebuild(); // reported
        index(name.trim()); // reported
    }

    @Retryable
    public void save(Object any) {}

    private void save(int count) {}

    void runSave() {
        save(1);
        save("a"); // reported
    }

    @Retryable
    public void tag(String ids[]) {}

    private void tag(int count) {}

    void runTag() {
        tag(1);
        tag(new String[0]); // reported
    }

    @Retryable
    public void store(long amount) {}

    private void store(String text) {}

    void runStore(int small) {
        store("x");
        store(1); // reported
        store(small); // reported
    }
}
