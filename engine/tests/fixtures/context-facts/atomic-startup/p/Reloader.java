package p;

import java.util.concurrent.atomic.AtomicBoolean;
import javax.annotation.PostConstruct;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import play.PlayPlugin;

class Reloader extends PlayPlugin {
    static final AtomicBoolean reloaded = new AtomicBoolean();

    @Override
    public void afterApplicationStart() {
        if (!reloaded.get()) {
            reloaded.set(true);
            register();
        }
    }

    @Override
    public void onApplicationStart() {
        markOnce();
    }

    private void markOnce() {
        if (!reloaded.get()) {
            reloaded.set(true);
            register();
        }
    }

    public void onRequest() {
        if (!reloaded.get()) {
            reloaded.set(true);
            register();
        }
    }

    private void register() {
    }
}

class Runner implements ApplicationRunner {
    private static final AtomicBoolean started = new AtomicBoolean();
    private static final AtomicBoolean built = new AtomicBoolean();

    @Override
    public void run(ApplicationArguments arguments) {
        if (!started.get()) {
            started.set(true);
            register();
        }
    }

    @PostConstruct
    void init() {
        if (!built.get()) {
            built.set(true);
            register();
        }
    }

    void later() {
        new Thread(() -> {
            if (!started.get()) {
                started.set(true);
                register();
            }
        }).start();
    }

    private static void register() {
    }
}
