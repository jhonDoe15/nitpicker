package outside;

import com.vendor.Sink;
import org.springframework.stereotype.Service;

@Service
class FromOverload {
    private final Overloaded tool;

    FromOverload(Shared shared) { tool = Overloaded.of(shared); }
}

@Service
class FromHelperOverload {
    private final OverloadedHelper tool;

    FromHelperOverload(Shared shared) { tool = new OverloadedHelper(shared); }
}

@Service
class WithFallback {
    private final Fallback tool;

    WithFallback(Shared shared) { tool = new Fallback(shared); }
}

@Service
class WithReplaced {
    private final BelowReplaced tool;

    WithReplaced(Shared shared) { tool = new BelowReplaced(shared); }
}

@Service
class SetsLater {
    private final Settable tool;

    SetsLater(Shared shared) {
        tool = new Settable();
        tool.setHttp(shared.http);
    }
}

@Service
class ThroughLibraryType {
    private Sink sink = new SinkTool();

    void setSink(Sink given) { sink = given; }
}

@Service
class ClientThroughBuilder {
    private final Built tool;

    ClientThroughBuilder(Shared shared) { tool = Built.builder().client(shared.http).build(); }
}

@Service
class NeverSets {
    private final Settable tool = new Settable();
}

@Service
class FromBlock {
    private final InBlock tool = new InBlock();
}

@Service
class ThroughOwnSteps {
    private final Built tool = Built.builder().url("u").build();
}

@Service
class CopiesBean {
    private final Wired tool = new Wired();
}
