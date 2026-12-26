package p;

import lombok.Builder;

@Builder
class Options {
    @Builder.Default
    private boolean quiet = false;
    @lombok.Builder.Default
    private int retries = 0;

    private boolean verbose = false;
}

class Plain {
    private int count = 0;
}
