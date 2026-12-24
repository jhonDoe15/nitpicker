package f;

import java.util.ArrayList;
import java.util.List;
import lombok.*;
import lombok.experimental.*;

@FieldDefaults(level = AccessLevel.PRIVATE, makeFinal = true)
class More {
    private final java.util.concurrent.locks.Lock one = new java.util.concurrent.locks.ReentrantLock();
    private final java.util.concurrent.locks.ReadWriteLock two = new java.util.concurrent.locks.ReentrantReadWriteLock();
    @NonFinal @Setter List open;
    @PackagePrivate @Getter List seen = new ArrayList();
    @With @NonFinal List kept;
    @Locked("one") void a(List raw) { raw.add((String) "a"); }
    @Locked.Read("two") int b(List raw) { List<String> s = raw; return s.size(); }
    @Locked.Write("two") void c() { new Thread().stop(); }
    @Tolerate void setOpen(String text) { open.add(text); }
    More(List open, List kept) {}
}
class MoreUse {
    void use(More more, List raw) {
        more.setOpen(raw); more.setOpen("a"); more.withKept(raw).getSeen().add("b");
    }
    @Builder MoreUse(List<String> names, List raw) {}
    @Builder(builderMethodName = "made", builderClassName = "Maker") static <T> MoreUse of(List<T> names, T one) { return null; }
    static void build(List raw) { MoreUse.builder().names(raw).raw(raw).build(); MoreUse.<String>made().names(raw).one((String) "a").build(); }
}
