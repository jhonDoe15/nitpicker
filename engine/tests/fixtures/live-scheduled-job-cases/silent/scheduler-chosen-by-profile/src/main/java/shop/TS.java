package shop; import org.springframework.context.annotation.*; @Configuration class TS { @Bean @Profile("test") org.springframework.scheduling.TaskScheduler taskScheduler(){ return new Noop(); } }
