package main

import (
	"context"
	"os"
	"sync"
	"time"
)

type seen struct {
	mutex sync.Mutex
	names map[string]bool // want map-only-grows
}

func (s *seen) add(name string) {
	s.mutex.Lock()
	defer s.mutex.Unlock()
	s.names[name] = true
}

func main() {
	ctx, cancel := context.WithTimeout(context.Background(), time.Hour)
	defer cancel()
	state := &seen{names: map[string]bool{}}
	time.AfterFunc(time.Minute, func() { state.add("late") })
	for ctx.Err() == nil {
		state.add(os.Args[0])
	}
}
