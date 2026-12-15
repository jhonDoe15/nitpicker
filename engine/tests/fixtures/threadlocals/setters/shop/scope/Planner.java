package shop.scope;

import java.time.Duration;

/** Sets Forecast's value around one piece of work and clears it through the setter in finally. */
class Planner {
    Duration plan(Runnable work) {
        try {
            Forecast.foresee(Duration.ofHours(2));
            work.run();
            return Forecast.haze();
        } finally {
            Forecast.foresee(null);
        }
    }
}
