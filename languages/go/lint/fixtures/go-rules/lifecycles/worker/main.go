package main

import (
	"sync"

	"fixtures/go-rules/lifecycles/worker/turns"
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
	state := &seen{names: map[string]bool{}}
	turns.Run(state.add)
}
