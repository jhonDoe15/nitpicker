package p;

import java.time.Clock;

class Pricing {
    private Clock clock = Clock.systemUTC();
    private int scale = 1;
    private int cap = 1;
    private int floor = 0;

    Clock clock() {
        return clock;
    }

    int scale() {
        return scale;
    }

    int cap() {
        return cap;
    }

    int floor() {
        return floor;
    }
}
