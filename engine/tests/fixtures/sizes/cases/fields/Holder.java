package cases.fields;

import java.util.Collections;
import java.util.List;

public final class Holder {
    private List<String> plain;
    private List<String> mixed;
    private List<String> cleared;
    private List<String> leaked;
    private List<String> filled;
    private List<String> viewed;

    public void setPlain(List<String> wanted) {
        plain = wanted;
    }

    public void setMixed(List<String> wanted) {
        mixed = wanted;
    }

    public void setCleared(List<String> wanted) {
        cleared = wanted;
    }

    public void setLeaked(List<String> wanted) {
        leaked = wanted;
    }

    public void setFilled(List<String> wanted) {
        filled = wanted;
    }

    public void fill() {
        List<String> made = Sink.empty();
        made.add("a");
        filled = made;
    }

    public void setViewed(List<String> wanted) {
        viewed = wanted;
    }

    public List<String> filled() {
        return filled;
    }

    public List<String> viewed() {
        Collections.synchronizedList(viewed).clear();
        return viewed;
    }

    public List<String> plain() {
        return plain;
    }

    public List<String> mixed() {
        return mixed;
    }

    public List<String> cleared() {
        cleared.clear();
        return cleared;
    }

    public List<String> leaked() {
        Sink.drain(leaked);
        return leaked;
    }
}
