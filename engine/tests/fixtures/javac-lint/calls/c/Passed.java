package c;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

class Passed {
    Plain plain;
    List raw;
    ArrayList array;
    Map map;
    Class type;
    Object o;

    void methods(List<String> names) {
        plain.count(raw);
        plain.both(map, raw);
        plain.both(null, raw);
        plain.any(raw);
        plain.same(raw);
        plain.objects(raw);
        plain.array(new List[0]);
        plain.spread(raw);
        plain.spread(raw, raw);
        plain.count(
            raw);
        plain
            .count(raw);
        plain.count(new ArrayList());
        plain.count((List) o);
        Shade.DARK.take(raw);
        o = Shade.count(array);
        Names.take(raw);
        Sink.names(raw);
        Plain.classes(type, null);
        Plain.classes(type, type);
        Box.Nest.Deep.take(raw);
        names.addAll(raw);
        names.containsAll(raw);
        String.join(",", names);
    }

    ArrayList<String> constructors() {
        new Plain(raw);
        new Plain(array);
        new Names(raw);
        new Box.Nest.Deep(raw);
        new Box.Nest<List<String>>(raw);
        ArrayList<String> copy = new ArrayList<String>(raw);
        o = new ArrayList<String>(raw);
        return new ArrayList<String>(raw);
    }
}
