package p;

import org.springframework.scheduling.annotation.Async;

public interface Sender {
    @Async
    void post();

    final class Plain implements Sender {
        private int posted;

        @Override
        public void post() {
            posted++;
        }
    }
}
