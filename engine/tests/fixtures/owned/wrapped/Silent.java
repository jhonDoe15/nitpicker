package wrapped;

import java.net.http.HttpClient;
import java.util.HashMap;
import java.util.Map;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.context.annotation.Bean;
import org.springframework.context.annotation.Configuration;
import org.springframework.stereotype.Component;
import org.springframework.stereotype.Controller;
import org.springframework.stereotype.Service;

@Service
class Given {
    private final QueryClient queries;

    Given(QueryClient queries) { this.queries = queries; }

    String up() { return queries.query("up"); }
}

@Service
class GivenOrDefault {
    private final HttpTool tool;

    @Autowired
    GivenOrDefault() { this(new HttpTool()); }

    GivenOrDefault(HttpTool tool) { this.tool = tool; }

    String docs(String url) { return tool.get(url); }
}

@Service
class PassesItsClientOn {
    private final OpenTool tool;

    PassesItsClientOn(HttpClient http) { this.tool = new OpenTool(http); }

    String docs(String url) { return tool.get(url); }
}

@Service
class NoClientInside {
    private final TextTool text = new TextTool();
    private final RequestText requests = new RequestText();

    String shout(String line) { return text.upper(line) + RequestText.accept(); }
}

@Configuration
class Wiring {
    @Bean
    HttpTool httpTool() { return new HttpTool(); }
}

@Component
class HttpToolFactory {
    HttpTool make() { return new HttpTool(); }
}

@Component
class ToolProvider {
    private final HttpTool tool = new HttpTool();

    HttpTool get() { return tool; }
}

@Service
class PerTenant {
    private final Map<String, QueryClient> clients = new HashMap<>();

    String up(String tenant, String url) {
        return clients.computeIfAbsent(tenant, key -> new QueryClient(url)).query("up");
    }
}

@Service
class ByAddressOfTheCall {
    String up(String url) { return new QueryClient(url).query("up"); }
}

@Service
class WithSetter {
    private HttpTool tool = new HttpTool();

    void setTool(HttpTool other) { this.tool = other; }

    String docs(String url) { return tool.get(url); }
}

class Unmanaged {
    private final HttpTool tool = new HttpTool();

    String docs(String url) { return tool.get(url); }
}

@Service
class InStaticField {
    private static final HttpTool TOOL = new HttpTool();

    String docs(String url) { return TOOL.get(url); }
}

@Controller
class PerCall {
    String docs(String url) {
        HttpTool tool = new HttpTool();
        return tool.get(url);
    }
}

@Service
class ThroughOwnHelper {
    String docs(String url) { return tool().get(url); }

    private HttpTool tool() {
        return new HttpTool();
    }
}
