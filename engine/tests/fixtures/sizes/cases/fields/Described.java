package cases.fields;

import java.util.List;
import java.util.Objects;

public final class Described {
    private List<String> items;
    private List<String> drained;

    public void set(List<String> given) {
        this.items = given;
    }

    public List<String> items() {
        return items;
    }

    public void setDrained(List<String> given) {
        this.drained = given;
    }

    public List<String> drained() {
        return drained;
    }

    public int drain() {
        Object[] all = {drained};
        int code = Objects.hash(all);
        ((List<?>) all[0]).clear();
        return code;
    }

    @Override
    public String toString() {
        StringBuilder text = new StringBuilder().append((Object) items);
        return text + String.valueOf((Object) items) + Objects.toString(items) + " " + items;
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Described that && Objects.equals(items, that.items)
                && ((Object) items).equals(that.items);
    }

    @Override
    public int hashCode() {
        return Objects.hash(items, "items") + Objects.hashCode(items) + items.hashCode();
    }
}
