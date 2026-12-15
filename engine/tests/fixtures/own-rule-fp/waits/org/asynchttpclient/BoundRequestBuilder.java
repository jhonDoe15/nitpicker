package org.asynchttpclient;

public interface BoundRequestBuilder {
    BoundRequestBuilder setRequestTimeout(int millis);

    ListenableFuture<Response> execute();
}
