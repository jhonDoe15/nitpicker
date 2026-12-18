package p;

import java.util.Map;
import javax.annotation.PostConstruct;
import org.springframework.beans.factory.InitializingBean;
import org.springframework.scheduling.annotation.Scheduled;
import org.springframework.stereotype.Service;

@Service
class Lifecycle implements InitializingBean {
    private Map<String, Integer> table;
    private String name;
    private Map<String, Integer> refreshed;
    private int count;
    private String label;

    Lifecycle() {
        count = 1;
        label = "cache";
    }

    @PostConstruct
    void init() {
        table = Map.copyOf(load());
        refreshed = load();
    }

    @Override
    public void afterPropertiesSet() {
        name = "ready";
    }

    @Scheduled(fixedDelay = 1000)
    void refresh() {
        refreshed = load();
    }

    int seen() {
        return count++;
    }

    private Map<String, Integer> load() {
        return Map.of(name, table.size());
    }
}
