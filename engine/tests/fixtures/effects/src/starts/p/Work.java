package p;

import java.util.concurrent.ExecutorService;

public interface Work {
    void run();

    final class First implements Work {
        private ExecutorService first;

        @Override
        public void run() {
            first.execute(() -> System.out.println(1));
        }
    }

    final class Second implements Work {
        private ExecutorService second;

        @Override
        public void run() {
            second.execute(() -> System.out.println(2));
        }
    }
}
