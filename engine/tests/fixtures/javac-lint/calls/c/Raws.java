package c;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

class Raws {
    Box box;
    Sink sink;
    List raw;
    ArrayList array;
    Map map;
    Comparable comparable;
    Object o;

    void members(List<String> names) {
        box.take("x");
        box.names(names);
        box.size(1);
        o = box.count(1);
        o = box.list(null);
        List<String> converted = box.list(null);
        sink.put(null);
        sink.all(null);
        sink.self(null).self(null);
        o = sink.generic(null, "z");
        sink.plain(1);
        box.take(raw);
        box.names(raw);
        raw.add(1);
        raw.addAll(raw);
        raw.toArray(new String[0]);
        raw.sort(null);
        raw.removeIf(null);
        array
            .add(
                1);
        comparable.compareTo(o);
        map.put(1, 2);
        map.get(1);
        this.raw.add(raw.add(1));
        o = raw.size() > 0 ? raw.add("x") : null;
        for (Object one : raw.subList(1, 2)) raw.remove(one);
        Runnable later = () -> raw.addAll(raw.subList(1, 2));
        raw.stream().map(null).filter(null);
        String text = (String) raw.stream().map(null).findFirst().get();
        List<String> part = raw.subList(1, 2);
        ((List) o).add(1);
        Map<String, List> lists = null;
        lists.get("x").add(1);
    }

    void constructors() {
        o = new Box("s");
        o = new Box("s", 1);
        o = new Box(1);
        o = new Box();
        o = new Box(null, "x");
        o = new Box(1, 2, 3L);
        o = new Box.Nest("s");
        o = new ArrayList(raw);
        o = new ArrayList(10);
        o = new HashMap(map);
        Box<String> converted = new Box("s");
        new Box(raw, "s");
    }
}
