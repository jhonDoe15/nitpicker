package p;

import org.springframework.scheduling.annotation.Async;

public class AsyncNotifier implements Notifier {
    @Async
    @Override
    public void note(String text) {
        System.out.println(text);
    }
}
