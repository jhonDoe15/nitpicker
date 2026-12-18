package p;

import org.springframework.boot.actuate.health.AbstractHealthIndicator;
import org.springframework.boot.actuate.health.Health;
import org.springframework.boot.actuate.health.HealthIndicator;

class DatabaseProbe implements HealthIndicator {
    @Override
    public Health health() {
        try {
            probe();
            return Health.up().build();
        } catch (Throwable t) {
            return Health.down(t).build();
        }
    }

    void probe() {
    }
}

class QuietProbe implements HealthIndicator {
    @Override
    public Health health() {
        try {
            return Health.up().build();
        } catch (Throwable t) {
            return Health.down().build();
        }
    }
}

class CacheProbe extends AbstractHealthIndicator {
    @Override
    protected void doHealthCheck(Health.Builder builder) {
        try {
            builder.up();
        } catch (Throwable t) {
            builder.down(t);
        }
    }
}

class Loader {
    Class<?> load(String name) {
        try {
            return Class.forName(name);
        } catch (Throwable t) {
            return wrap(t);
        }
    }

    Class<?> wrap(Throwable t) {
        return null;
    }
}

class HopefulProbe implements HealthIndicator {
    @Override
    public Health health() {
        try {
            return Health.up().build();
        } catch (Throwable t) {
            return Health.up().withDetail("error", t.getMessage()).build();
        }
    }
}
