package f;

import java.io.*;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.locks.ReentrantLock;
import lombok.*;
import lombok.extern.java.Log;

@Log
class Uses {
    private final Object guard = new Object();
    void order(List raw, List<String> named) {
        Order made = Order.builder().items(raw).names(raw).row(raw).rows(raw).old("a").build();
        made.setOld(made.getOld());
        List<String> names = (List<String>) made.getNames();
        Order next = made.withTail(raw).toBuilder().tail(raw).build();
        Derived derived = Derived.builder().base(raw).more(raw).build();
        Tools.made().add("a");
        Tools.size(raw);
        Point point = Point.of(raw, (String) "p");
        Fluent fluent = new Fluent().parts(raw).raws(raw);
        fluent.raws().add(1);
        String key = (String) Named.Fields.a;
        Held<String> held = Held.make("a", raw);
        String item = (String) held.getItem();
        Held rough = Held.make(raw, raw);
        rough.getOthers().add("a");
        new Failure("m", new Failure());
        log.info((String) key);
    }
    @Synchronized void locked(List raw) { raw.add("a"); }
    @Synchronized("guard") void lockedOn(List raw) { raw.add("a"); }
    @SneakyThrows void close(List raw) {
        @Cleanup InputStream in = new FileInputStream((String) "f");
        @Cleanup("close") val out = new FileOutputStream("f");
        in.read(); raw.add(1);
        val list = new ArrayList();
        list.add("a");
        for (val one : raw) { one.toString(); }
        var other = (String) "b";
        new Thread().stop();
    }
    void checked(@NonNull List raw, @NonNull String s) { raw.add(s); String t = (String) s; }
}
