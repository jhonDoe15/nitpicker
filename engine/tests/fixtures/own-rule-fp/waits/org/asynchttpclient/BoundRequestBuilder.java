package org.asynchttpclient;

public interface BoundRequestBuilder {
    ListenableFuture<Response> execute();
}
