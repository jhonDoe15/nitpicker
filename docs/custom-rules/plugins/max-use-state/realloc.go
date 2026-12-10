package main

import "unsafe"

// cabiRealloc is the allocator the engine calls to hand the plugin strings and lists. TinyGo's wasm-unknown target
// does not export one, so the plugin does.
//
//go:wasmexport cabi_realloc
func cabiRealloc(old unsafe.Pointer, oldSize, align, newSize uint32) unsafe.Pointer {
	if newSize == 0 {
		return unsafe.Pointer(uintptr(align))
	}
	buffer := make([]byte, newSize+align)
	at := (uintptr(unsafe.Pointer(&buffer[0])) + uintptr(align) - 1) &^ (uintptr(align) - 1)
	if old != nil {
		copy(unsafe.Slice((*byte)(unsafe.Pointer(at)), oldSize), unsafe.Slice((*byte)(old), oldSize))
	}
	return unsafe.Pointer(at)
}
