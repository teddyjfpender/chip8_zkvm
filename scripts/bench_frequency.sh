#!/bin/bash
# Run the proving frequency benchmark
#
# Usage: ./scripts/bench_frequency.sh
#
# This measures proving throughput in kHz (thousands of CHIP-8 cycles per second)

set -e

echo "Building and running proving frequency benchmark..."
echo ""

cargo bench --features stwo -- "proving_frequency" 2>&1 | grep -A 20 "Frequency Benchmark"

echo ""
echo "For full Criterion benchmarks with HTML reports, run:"
echo "  cargo bench --features stwo"
