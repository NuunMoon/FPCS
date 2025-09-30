#!/bin/sh

set -e

# Change to the directory of this script so relative paths work
cd "$(dirname "$0")"

TOP=spi
JSON=$TOP.json
ASC=$TOP.asc
BIN=$TOP.bin

# Synthesize with Yosys
yosys -p "synth_ice40 -top top -json $JSON" $TOP.v

# Place-and-route with nextpnr
nextpnr-ice40 --up5k --package sg48 --json $JSON --pcf $TOP.pcf --asc $ASC

# Convert to bitstream
icepack $ASC $BIN
