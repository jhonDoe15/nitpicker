package p;

import java.util.List;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;

/** When the value counts as reused. */
public class Flow {
    private final ConcurrentMap<String, List<String>> shared = new ConcurrentHashMap<>();
    private List<String> kept;

    void readBefore(String key, List<String> value) {
        value.add("a");
        shared.putIfAbsent(key, value);
    }

    void readAfterBranch(String key, List<String> value, boolean flag) {
        shared.putIfAbsent(key, value);
        if (flag) {
            value.add("a");
        }
    }

    void readInOtherArm(String key, List<String> value, boolean flag) {
        if (flag) {
            shared.putIfAbsent(key, value);
        } else {
            value.add("a");
        }
    }

    void readInOtherCase(String key, List<String> value, int kind) {
        switch (kind) {
            case 1:
                shared.putIfAbsent(key, value);
                break;
            default:
                value.add("a");
        }
    }

    void readAfterEarlyReturn(String key, List<String> value, boolean flag) {
        shared.putIfAbsent(key, value);
        if (flag) {
            return;
        }
        value.add("a");
    }

    void readAfterReturnInBlock(String key, List<String> value, boolean flag) {
        if (flag) {
            shared.putIfAbsent(key, value);
            return;
        }
        value.add("a");
    }

    void readAfterThrowInBlock(String key, List<String> value, boolean flag) {
        if (flag) {
            shared.putIfAbsent(key, value);
            throw new IllegalStateException();
        }
        value.add("a");
    }

    void writtenFirst(String key, List<String> value, List<String> fresh) {
        shared.putIfAbsent(key, value);
        value = fresh;
        value.add("a");
    }

    void writtenInBranchOnly(String key, List<String> value, List<String> fresh, boolean flag) {
        shared.putIfAbsent(key, value);
        if (flag) {
            value = fresh;
        }
        value.add("a");
    }

    void otherVariableRead(String key, List<String> value, List<String> other) {
        shared.putIfAbsent(key, value);
        other.add("a");
    }

    void sameCallInLoop(String key, List<String> value) {
        for (int i = 0; i < 2; i++) {
            shared.putIfAbsent(key + i, value);
        }
    }

    void loopWritesValue(String key) {
        for (int i = 0; i < 2; i++) {
            List<String> value = new java.util.ArrayList<>();
            shared.putIfAbsent(key + i, value);
        }
    }

    void loopAssignsValue(String key, List<String> value) {
        for (int i = 0; i < 2; i++) {
            value = make();
            shared.putIfAbsent(key + i, value);
        }
    }

    void loopThenLeave(String key, List<String> value) {
        while (true) {
            shared.putIfAbsent(key, value);
            break;
        }
    }

    void readBeforeCallInLoop(String key, List<String> value) {
        for (int i = 0; i < 2; i++) {
            value.add("a");
            shared.putIfAbsent(key + i, value);
        }
    }

    void readAfterLoop(String key, List<String> value) {
        for (int i = 0; i < 2; i++) {
            shared.putIfAbsent(key + i, value);
        }
        value.add("a");
    }

    void readInTry(String key, List<String> value) {
        try {
            shared.putIfAbsent(key, value);
        } finally {
            value.add("a");
        }
    }

    void readAsComparison(String key, List<String> value) {
        shared.putIfAbsent(key, value);
        if (value == null) {
            return;
        }
    }

    void readAsArgument(String key, List<String> value) {
        shared.putIfAbsent(key, value);
        System.out.println(value);
    }

    void readAsStore(String key, List<String> value) {
        shared.putIfAbsent(key, value);
        kept = value;
    }

    List<String> kept() {
        return kept;
    }

    void readInKeyOnlyIsQuiet(String key, List<String> value) {
        shared.putIfAbsent(value.toString(), value);
    }

    void twoCallsOneFinding(String key, List<String> value) {
        shared.putIfAbsent(key, value);
        shared.putIfAbsent(key + "2", value);
        value.add("a");
    }

    void twoVariablesTwoFindings(String key, List<String> first, List<String> second) {
        shared.putIfAbsent(key, first);
        shared.putIfAbsent(key + "2", second);
        first.add("a");
        second.add("b");
    }

    void copyNamesTheSource(String key, List<String> value) {
        List<String> copy = value;
        shared.putIfAbsent(key, copy);
        value.add("a");
    }

    void copyReadOnTheCopy(String key, List<String> value) {
        List<String> copy = value;
        shared.putIfAbsent(key, value);
        copy.add("a");
    }

    void copyOfLocalNamesTheLocal(String key) {
        List<String> original = new java.util.ArrayList<>();
        List<String> copy = original;
        shared.putIfAbsent(key, copy);
        original.add("a");
    }

    void copyOfOtherIsQuiet(String key, List<String> first, List<String> second) {
        List<String> copy = first;
        shared.putIfAbsent(key, copy);
        second.add("a");
    }

    List<String> make() {
        return new java.util.ArrayList<>();
    }
}
