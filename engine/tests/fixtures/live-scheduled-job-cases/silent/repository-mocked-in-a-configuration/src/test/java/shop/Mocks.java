package shop; import org.springframework.context.annotation.*; class Mocks { @Bean @Primary EventRepository r(){ return org.mockito.Mockito.mock(EventRepository.class);} }
