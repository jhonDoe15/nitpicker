package software.amazon.awssdk.services.s3;

import java.util.concurrent.CompletableFuture;
import software.amazon.awssdk.core.SdkClient;

public interface S3AsyncClient extends SdkClient {
  CompletableFuture<String> deleteObject(String key);
}
