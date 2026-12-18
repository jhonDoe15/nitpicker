package p;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Executor;
import javax.annotation.PostConstruct;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.context.event.ApplicationReadyEvent;
import org.springframework.context.event.EventListener;
import org.springframework.stereotype.Component;

@Component
class Handlers {
    private final Map<String, Handler> byKind = new HashMap<>();
    private final Map<String, Handler> byName = new HashMap<>();
    private final List<String> ready = new ArrayList<>();
    private final List<String> late = new ArrayList<>();
    private final List<String> open = new ArrayList<>();
    private final Executor executor;

    Handlers(Executor executor) {
        this.executor = executor;
    }

    @Autowired
    void setHandlers(List<Handler> handlers) {
        handlers.forEach(handler -> byKind.put(handler.kind(), handler));
    }

    @PostConstruct
    void init() {
        index();
        executor.execute(() -> late.add("x"));
    }

    private void index() {
        byName.put("first", new Handler());
    }

    @EventListener(ApplicationReadyEvent.class)
    void onReady() {
        ready.add("up");
    }

    public void register(String name) {
        open.add(name);
    }

    Handler find(String kind) {
        return byKind.get(kind);
    }
}

class Handler {
    String kind() {
        return "kind";
    }
}
