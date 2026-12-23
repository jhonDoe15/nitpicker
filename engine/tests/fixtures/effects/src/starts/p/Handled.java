package p;

import org.springframework.kafka.annotation.KafkaHandler;
import org.springframework.kafka.annotation.KafkaListener;

@KafkaListener(topics = "handled")
public class Handled {
    @KafkaHandler
    public void text(String body) {}
}
