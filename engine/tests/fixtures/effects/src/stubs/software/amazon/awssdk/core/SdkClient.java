package software.amazon.awssdk.core;

public interface SdkClient {
    String serviceName();

    String send(String body);
}
