class Locks {
    static int count;
    void increment() {
        synchronized (getClass()) { count++; }
    }
    void read() {
        synchronized (this.getClass()) { System.out.println(Locks.count); }
    }
    void empty() {
        synchronized (getClass()) {}
    }
    void safe(Object other) {
        synchronized (Locks.class) { count++; }
        synchronized (other.getClass()) { count++; }
        Class<?> lock = getClass();
        synchronized (lock) { count++; }
    }
}
class Child extends Locks {}
class Alone {
    static int value, count;
    void update() {
        synchronized (getClass()) { value = 2; } synchronized (getClass()) { value++; }
    }
    void unrelated() {
        synchronized (getClass()) { Locks.count++; }
        value++;
    }
}
final class Closed {
    static int value;
    void update() {
        synchronized (getClass()) { value++; }
    }
}
class Constants {
    static final int LIMIT = 42;
    void print() {
        synchronized (getClass()) { System.out.println(LIMIT); }
    }
}
enum Plain {
    ONE;
    static int total;
    void add() {
        synchronized (getClass()) { total++; }
    }
}
enum Bodied {
    ONE { void run() { } };
    static int total;
    void add() {
        synchronized (getClass()) { total++; }
    }
}
record Pair(int left) {
    static int total;
    void add() {
        synchronized (getClass()) { total++; }
    }
}
class Casts {
    static int total;
    void object() {
        synchronized (((Object) this).getClass()) { total++; }
    }
    void own() {
        synchronized (((Casts) this).getClass()) { total++; }
    }
}
