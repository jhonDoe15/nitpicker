package org.springframework.kafka.core;

import org.apache.kafka.clients.producer.ProducerRecord;

public interface KafkaOperations<K, V> {
    Object send(String topic, V value);

    Object send(ProducerRecord<K, V> record);
}
