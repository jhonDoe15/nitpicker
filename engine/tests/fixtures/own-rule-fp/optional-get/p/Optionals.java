package p;

import java.util.Optional;

public class Optionals {
    private Optional<String> groupId = Optional.empty();

    void callResult(Info info) {
        if (info.command().isPresent()) {
            run(info.command().get());
        }
    }

    void fieldChain() {
        if (this.groupId.isPresent()) {
            run(this.groupId.get());
        }
    }

    boolean andGuard(Optional<Parent> parent) {
        return parent.isPresent() && parent.get().isActive();
    }

    boolean orGuard(Optional<Parent> parent) {
        return parent.isEmpty() || parent.get().isActive();
    }

    void earlyExit(Info info) {
        if (info.command().isEmpty()) {
            return;
        }
        run(info.command().get());
    }

    void unguarded(Optional<String> value) {
        run(value.get());
    }

    void otherReceiver(Optional<String> a, Optional<String> b) {
        if (a.isPresent()) {
            run(b.get());
        }
    }

    boolean wrongSide(Optional<Parent> parent) {
        return parent.get().isActive() && parent.isPresent();
    }

    void argumentCall(Info info) {
        if (info.lookup("a").isPresent()) {
            run(info.lookup("a").get());
        }
    }

    void iteratorCall(java.util.Iterator<Optional<String>> items) {
        if (items.next().isPresent()) {
            run(items.next().get());
        }
    }

    void run(String value) {}

    interface Info {
        Optional<String> command();

        Optional<String> lookup(String key);
    }

    interface Parent {
        boolean isActive();
    }
}
