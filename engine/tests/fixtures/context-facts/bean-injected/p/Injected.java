package p;

import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.stereotype.Component;

@Component
class Injected {
    @Value("${job.interval:5}")
    private int interval;
    @Autowired
    private Clock clock;
    @Value("${job.limit:5}")
    private int limit;

    int interval() {
        return interval + clock.hashCode();
    }

    public void setLimit(int limit) {
        this.limit = limit;
    }
}

class Clock {
}
