package shop;
import org.springframework.context.annotation.*;
import org.springframework.boot.autoconfigure.condition.*;
import org.springframework.scheduling.annotation.EnableScheduling;
@Configuration @Profile("!test")
public class Sched {@EnableScheduling static class On {}}
