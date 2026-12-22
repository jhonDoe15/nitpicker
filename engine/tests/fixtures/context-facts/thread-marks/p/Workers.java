package p;

import java.io.IOException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.annotation.PreDestroy;
import org.springframework.boot.ApplicationArguments;
import org.springframework.boot.ApplicationRunner;
import org.springframework.context.Lifecycle;
import org.springframework.web.bind.annotation.RequestMapping;

class Listener implements Lifecycle {
    private final AtomicBoolean running = new AtomicBoolean();

    @Override
    public void start() {
        Thread listener = new Thread(this::listen, "cache-listener");
        listener.setDaemon(true);
        listener.start();
        running.set(true);
    }

    @Override
    public void stop() {
        running.set(false);
    }

    @Override
    public boolean isRunning() {
        return running.get();
    }

    void onDelete(String key) {
        new Thread(() -> cleanup(key)).start();
    }

    private void listen() {
    }

    private void cleanup(String key) {
    }
}

class Runner implements ApplicationRunner {
    @Override
    public void run(ApplicationArguments arguments) {
        new Thread(this::warm).start();
    }

    private void warm() {
    }
}

class Poller implements Runnable {
    private volatile boolean stopped;
    private final Object lock = new Object();

    @Override
    public void run() {
        while (!stopped) {
            process();
            try {
                Thread.sleep(500);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            sleepQuietly(500);
        }
    }

    private void sleepQuietly(long millis) {
        try {
            Thread.sleep(millis);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    void pace() throws InterruptedException {
        while (!stopped) {
            process();
            Thread.sleep(500);
        }
    }

    void work(ExecutorService pool) {
        pool.submit(() -> {
            while (!stopped) {
                process();
                try {
                    Thread.sleep(500);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
            }
        });
    }

    void send() throws InterruptedException {
        for (int attempt = 1; attempt <= 3; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                Thread.sleep(2000);
            }
        }
    }

    void sendForever() throws InterruptedException {
        for (int attempt = 1; attempt <= 500; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                Thread.sleep(2000);
            }
        }
    }

    void sendUnderLock() throws InterruptedException {
        synchronized (lock) {
            for (int attempt = 1; attempt <= 3; attempt++) {
                try {
                    write();
                    return;
                } catch (IOException e) {
                    Thread.sleep(2000);
                }
            }
        }
    }

    @RequestMapping("/send")
    void sendOnRequest() throws InterruptedException {
        for (int attempt = 1; attempt <= 3; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                TimeUnit.SECONDS.sleep(2);
            }
        }
    }

    void waitForOthers() throws InterruptedException {
        Thread.sleep(1000);
        process();
    }

    @PreDestroy
    void drain() throws InterruptedException {
        while (busy()) {
            Thread.sleep(100);
        }
    }

    private boolean busy() {
        return false;
    }

    private void process() {
    }

    private void write() throws IOException {
    }

    void sendFromFarBack() throws InterruptedException {
        for (int attempt = -1000; attempt < 10; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                Thread.sleep(2000);
            }
        }
    }

    void sendElevenTimes() throws InterruptedException {
        for (int attempt = 0; attempt <= 10; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                Thread.sleep(2000);
            }
        }
    }

    void sendTenTimes() throws InterruptedException {
        for (int attempt = 0; attempt < 10; attempt++) {
            try {
                write();
                return;
            } catch (IOException e) {
                Thread.sleep(2000);
            }
        }
    }
}

class LockedPoller implements Runnable {
    private volatile boolean stopped;
    private final java.util.concurrent.locks.ReentrantLock held = new java.util.concurrent.locks.ReentrantLock();

    @Override
    public void run() {
        while (!stopped) {
            held.lock();
            try {
                Thread.sleep(500);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } finally {
                held.unlock();
            }
        }
    }
}
