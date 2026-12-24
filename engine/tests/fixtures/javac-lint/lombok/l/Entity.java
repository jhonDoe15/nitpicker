package l;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import lombok.Builder;
import lombok.Data;
import lombok.EqualsAndHashCode;
import lombok.Value;

@Data
class Entity<T> {
    private List tags;
    private List<String> names = new ArrayList();
    private Map<String, List> groups;
    private T payload;
    @Deprecated
    private String code;

    void fill(Object value) {
        tags.add("x");
        names = (List<String>) value;
        payload = (T) value;
        setTags(new ArrayList());
        setNames(tags);
        List<String> read = getTags();
        getTags().add("y");
        getGroups().get("a").add(Legacy.LIMIT);
        getCode();
        setCode((String) getCode());
    }
}

@Data
@EqualsAndHashCode(callSuper = true)
class Child extends Entity<String> {
    private Map settings = new HashMap();

    void use() {
        String own = (String) getPayload();
        settings.put("a", Legacy.name());
        getSettings().put(1, 2);
    }
}

@Value
@Builder
class Settings {
    List<String> hosts;
    List ports;
    int limit;

    static Settings of(Object value) {
        List<String> hosts = (List<String>) value;
        Settings made = Settings.builder().hosts(hosts).ports(hosts).limit(Legacy.LIMIT).build();
        Settings raw = Settings.builder().hosts(made.getPorts()).build();
        made.getPorts().add(1);
        return raw;
    }
}
