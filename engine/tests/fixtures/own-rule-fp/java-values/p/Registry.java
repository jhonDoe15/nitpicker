package p;

import java.util.ArrayList;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.springframework.stereotype.Component;
import org.springframework.web.bind.annotation.PostMapping;

enum Kind { FAST, SLOW }

@Component
class Registry {
    private Map<Kind, String> handlers = new EnumMap<>(Kind.class);
    private Map<Kind, String> byKind = new HashMap<>();
    private Set<Kind> seen = new HashSet<>();
    private Set<Kind> flags = EnumSet.noneOf(Kind.class);
    private Map<Kind, List<String>> history = new EnumMap<>(Kind.class); // reported
    private Map<Kind, Object> buckets = new EnumMap<>(Kind.class);
    private Map<String, String> byName = new HashMap<>(); // reported
    private List<Kind> log = new ArrayList<>(); // reported

    @PostMapping("/record")
    void record(Kind kind, String value) {
        handlers.put(kind, value);
        byKind.put(kind, value);
        seen.add(kind);
        flags.add(kind);
        history.computeIfAbsent(kind, k -> new ArrayList<>()).add(value);
        ((List<String>) buckets.computeIfAbsent(kind, k -> new ArrayList<String>())).add(value);
        byName.put(value, value);
        log.add(kind);
    }
}
