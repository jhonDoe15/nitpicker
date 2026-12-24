package shop;

import org.springframework.boot.autoconfigure.SpringBootApplication;

@SpringBootApplication @org.springframework.context.annotation.ComponentScan(excludeFilters=@org.springframework.context.annotation.ComponentScan.Filter(type=org.springframework.context.annotation.FilterType.ASSIGNABLE_TYPE, classes=Sched.class))
public class App {}
