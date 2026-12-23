package io.awspring.cloud.sqs.operations;

public interface SqsOperations {
    Object send(String queue, Object payload);
}
