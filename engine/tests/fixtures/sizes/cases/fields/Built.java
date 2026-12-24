package cases.fields;

import java.util.ArrayList;
import java.util.List;
import org.springframework.web.bind.annotation.RequestBody;

public final class Built {
    public List<String> built(@RequestBody List<String> body) {
        return Bundle.builder().names(body).fixed(List.of("a")).build().names();
    }

    public List<String> builtFixed(@RequestBody List<String> body) {
        return Bundle.builder().names(body).fixed(List.of("a")).build().fixed();
    }

    public List<String> builtTrimmed(@RequestBody List<String> body) {
        Bundle bundle = Bundle.builder().emptied(body).fixed(List.of("a")).build();
        bundle.trim();
        return bundle.emptied();
    }

    public List<String> set(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setPlain(body);
        return holder.plain();
    }

    public List<String> setTwice(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setMixed(body);
        holder.setMixed(List.of("a", "b"));
        return holder.mixed();
    }

    public List<String> setThenCleared(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setCleared(body);
        return holder.cleared();
    }

    public List<String> setThenDrained(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setLeaked(body);
        return holder.leaked();
    }

    public List<String> throughBase(@RequestBody List<String> body) {
        Child child = new Child();
        child.set(body);
        child.trim();
        return child.peek();
    }

    public List<String> resetByBase(@RequestBody List<String> body) {
        Child child = new Child();
        child.set(body);
        child.reset();
        return child.peek();
    }

    public List<String> appended(@RequestBody List<String> body) {
        Menu menu = new Menu(new ArrayList<>(List.of("a")));
        menu.add(body);
        return menu.items();
    }

    public List<String> filledDefault(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setFilled(body);
        holder.fill();
        return holder.filled();
    }

    public List<String> throughView(@RequestBody List<String> body) {
        Holder holder = new Holder();
        holder.setViewed(body);
        return holder.viewed();
    }

    public List<String> described(@RequestBody List<String> body) {
        Described held = new Described();
        held.set(body);
        return held.items();
    }

    public List<String> describedThenDrained(@RequestBody List<String> body) {
        Described held = new Described();
        held.setDrained(new ArrayList<>(body));
        held.drain();
        return held.drained();
    }
}
