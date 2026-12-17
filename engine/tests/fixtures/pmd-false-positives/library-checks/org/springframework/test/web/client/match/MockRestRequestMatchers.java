package org.springframework.test.web.client.match;

import org.springframework.test.web.client.RequestMatcher;

public class MockRestRequestMatchers {
    public static RequestMatcher requestTo(String url) { return request -> {}; }
}
