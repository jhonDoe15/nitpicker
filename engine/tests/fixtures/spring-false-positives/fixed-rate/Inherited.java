package shop;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import org.springframework.scheduling.annotation.Async;
import org.springframework.scheduling.annotation.Scheduled;

@Async("jobs")
@Retention(RetentionPolicy.RUNTIME)
@interface Detached {}

@Async
abstract class AsyncBase {}

interface AsyncContract {
    @Async
    void refresh();

    void poll();
}

class FromSuperclass extends AsyncBase {
    @Scheduled(fixedRate = 1001) // reported
    void sweep() {}
}

class FromInterface implements AsyncContract {
    @Override
    @Scheduled(fixedRate = 1002) // reported
    public void refresh() {}

    @Override
    @Scheduled(fixedRate = 1003)
    public void poll() {}
}

class FromComposed {
    @Detached
    @Scheduled(fixedRate = 1004) // reported
    void sweep() {}

    @Scheduled(fixedRate = 1005)
    void other() {}
}

@Detached
class ComposedOnClass {
    @Scheduled(fixedRate = 1006) // reported
    void sweep() {}
}

class Plain extends Thread {
    @Scheduled(fixedRate = 1007)
    void sweep() {}
}
