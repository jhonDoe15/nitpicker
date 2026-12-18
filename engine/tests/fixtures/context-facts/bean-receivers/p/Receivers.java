package p;

import javax.annotation.PostConstruct;
import org.springframework.stereotype.Service;

@Service
class Receivers {
    private int copied;
    private int shadowed;
    private int ready;

    @PostConstruct
    void init() {
        copied = 1;
        shadowed = 1;
        ready = 1;
    }

    public void copyTo(Receivers other) {
        other.copied = copied;
    }

    public void tick() {
        for (int shadowed = 0; shadowed < 3; shadowed++) {
            System.out.println(shadowed);
        }
        shadowed = 5;
    }
}
