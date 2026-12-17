package org.springframework.test.web.client;

public interface RequestMatcher {
    void match(Object request);
}
