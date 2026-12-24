package shop;
import org.springframework.context.annotation.*;
import org.springframework.boot.autoconfigure.condition.*;
import org.springframework.scheduling.annotation.EnableScheduling;
@Configuration @EnableScheduling @ConditionalOnProperty(name="relay.on", matchIfMissing=true)
public class Sched {}
