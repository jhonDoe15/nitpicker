package shop.scope;

import java.time.Duration;

/** Its setter keeps null as null, and Planner calls it with null in a finally block: haze is not reported. */
public class Forecast {
    private static final ThreadLocal<Duration> haze = new ThreadLocal<>();

    public static Duration haze() {
        return haze.get();
    }

    public static void foresee(Duration window) {
        haze.set(window != null ? window.abs() : null);
    }
}
