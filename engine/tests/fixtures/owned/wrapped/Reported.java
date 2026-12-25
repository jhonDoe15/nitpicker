package wrapped;

import javax.annotation.PostConstruct;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Service;

@Component
class InConstructor {
    private final QueryClient queries;

    InConstructor(String url) {
        this.queries = new QueryClient(url);
    }

    String up() { return queries.query("up"); }
}

@Service
class InField {
    private HttpTool tool = new HttpTool();

    String docs(String url) { return tool.get(url); }
}

@Component
class AfterStart {
    private HttpTool tool;

    @PostConstruct
    void start() {
        tool = new HttpTool();
    }

    String docs(String url) { return tool.get(url); }
}

@Service
class ThroughFactoryMethod {
    private final QueryClient queries = QueryClient.create("https://metrics.example.com");

    String up() { return queries.query("up"); }
}

@Service
class BehindInterface {
    private final RateSource rates = new HttpRateSource();

    String euro() { return rates.rate("EUR"); }
}

@Service
class TwoLevelsDown {
    private final AlertSender alerts = new AlertSender();

    String warn(String text) { return alerts.send(text); }
}
