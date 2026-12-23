package p;

import java.util.concurrent.CompletableFuture;
import java.util.function.Consumer;

class Futures {
    interface Container {
        void stop(Runnable done);
    }

    interface Client {
        void send(Consumer<String> ok);
        void start(Runnable done);
    }

    void stops(Container container) {
        CompletableFuture<Void> stopped = new CompletableFuture<>();
        container.stop(() -> stopped.complete(null));
        stopped.join();
    }

    void stopsInBlock(Container container) {
        CompletableFuture<Void> stopped = new CompletableFuture<>();
        container.stop(() -> {
            stopped.complete(null);
        });
        stopped.join();
    }

    void sends(Client client) {
        CompletableFuture<String> sent = new CompletableFuture<>(); // reported
        client.send(value -> sent.complete(value));
        sent.join();
    }

    void starts(Client client) {
        CompletableFuture<Void> started = new CompletableFuture<>(); // reported
        client.start(() -> started.complete(null));
        started.join();
    }

    void worksFirst(Container container) {
        CompletableFuture<Void> flushed = new CompletableFuture<>(); // reported
        container.stop(() -> {
            flush();
            flushed.complete(null);
        });
        flushed.join();
    }

    void flush() {
    }
}
