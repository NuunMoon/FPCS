#!/bin/sh

# Synthesize with Yosys
yosys -p "synth_ice40 -top top -json blink.json" blink.v

# Place-and-route with nextpnr
nextpnr-ice40 --up5k --package sg48 --json blink.json --pcf blink.pcf --asc blink.asc

# Convert to bitstream
icepack blink.asc blink.bin

