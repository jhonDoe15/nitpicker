package l;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import lombok.Getter;
import lombok.NonNull;
import lombok.RequiredArgsConstructor;
import lombok.SneakyThrows;
import lombok.extern.slf4j.Slf4j;
import lombok.val;

@Slf4j
@RequiredArgsConstructor
class Service {
    private final List<String> names;
    @NonNull
    private final Entity entity;
    @Getter(lazy = true)
    private final List cached = new ArrayList(names);

    static Service of(List raw) {
        return new Service(raw, new Entity());
    }

    @SneakyThrows
    void load(Object value) {
        log.info("loading {}", Legacy.name());
        List<String> typed = (List<String>) value;
        getCached().add("x");
        entity.setPayload("p");
        Legacy.gone();
        if (typed.isEmpty()) {
            throw new IOException((String) names.get(0));
        }
    }

    void values(List raw) {
        val first = names.get(0);
        val all = raw;
        all.add(first);
        Legacy.count(raw);
        new Legacy().old = 1;
    }
}
