We should run a full game of Worms and dump the trace into a test artifacts file. that can serve as our benchmark for CI and benchmarking Stwo performance on this Worms VM. 

further we can use that to profile Stwo against our VM and see where there are inefficiencies. This will give us an indication on where improvements need to be made. specifically if we were optimizing Stwo-class code:
1. Profile first (perf, vtune, or samply; plus flamegraphs). Find the top 3 kernels.
2.	Make Rust do the obvious CPU things:
- explicit SIMD via std::arch where it matters  ￼
- structure-of-arrays layouts
- big batched work units to avoid overhead
- pin threads / tune Rayon-like scheduling if applicable
3. If you still need more:
- implement just those top kernels in C/asm/Zig behind an FFI boundary (or even use GPU),
- keep the rest in Rust for safety + maintainability.

then for example when we know this we can implement the top kernels per distribution (e.g. Apple M-Series, etc -- building these kernerls in Zig or asm or C would be really cool)