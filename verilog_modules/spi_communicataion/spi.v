// Simple SPI slave for iCE40 UP5K
// SPI mode 0 (CPOL=0, CPHA=0):
//  - Sample MOSI on rising edge of SCK
//  - Change MISO on falling edge of SCK
// CS is active-low.

module spi_slave (
    input  wire sck,
    input  wire cs,    // active low
    input  wire mosi,
    output reg  miso
);
    // Receive domain (posedge SCK)
    reg [2:0] rx_bitcnt;
    reg [7:0] rx_shift;

    // Transmit domain (negedge SCK)
    reg [2:0] tx_bitcnt;
    reg [7:0] tx_shift;

    // Response generation
    reg [7:0] resp_byte;
    reg       resp_valid;  // set when a new response is ready (written only on posedge SCK)
    reg [7:0] counter;

    // Power-up defaults (supported on iCE40 with Yosys init mapping)
    initial begin
        rx_bitcnt  = 3'd0;
        rx_shift   = 8'd0;
        tx_bitcnt  = 3'd0;
        tx_shift   = 8'd0;
        resp_byte  = 8'd0;
        resp_valid = 1'b0;
        counter    = 8'd0;
        miso       = 1'b0;
    end

    // Async reset when CS deasserts (goes high)
    always @(posedge cs) begin
        rx_bitcnt  <= 3'd0;
        rx_shift   <= 8'd0;
        tx_bitcnt  <= 3'd0;
        tx_shift   <= 8'd0;
        resp_valid <= 1'b0;
        miso       <= 1'b0;
        // counter intentionally preserved across transactions
    end

    // Receive: sample MOSI on rising SCK when CS is active (low)
    always @(posedge sck) begin
        if (!cs) begin
            // Shift in MSB-first
            rx_shift <= {rx_shift[6:0], mosi};

            if (rx_bitcnt == 3'd7) begin
                // Completed a byte this edge (include current MOSI bit)
                if ({rx_shift[6:0], mosi} == 8'h01) begin
                    resp_byte  <= counter;
                    counter    <= counter + 8'd1;
                end else begin
                    resp_byte  <= 8'h00; // default response for other bytes
                end
                resp_valid <= 1'b1;   // mark response ready; will be consumed in TX domain
                rx_bitcnt  <= 3'd0;
            end else begin
                rx_bitcnt  <= rx_bitcnt + 3'd1;
            end

            // Auto-clear resp_valid early in the next byte so it is a single-byte response
            if (resp_valid && rx_bitcnt == 3'd1) begin
                resp_valid <= 1'b0;
            end
        end
    end

    // Transmit: update MISO on falling SCK when CS is active (low)
    always @(negedge sck) begin
        if (!cs) begin
            // At the start of a TX byte, if a response is ready, load it
            if (tx_bitcnt == 3'd0 && resp_valid) begin
                tx_shift <= resp_byte;
            end else if (tx_bitcnt != 3'd0) begin
                tx_shift <= {tx_shift[6:0], 1'b0};
            end

            // Drive current MSB and advance bit counter
            miso      <= tx_shift[7];
            tx_bitcnt <= tx_bitcnt + 3'd1;
        end
    end
endmodule

// Top-level module maps pins and instantiates the SPI slave
module top (
    input  wire cs,
    input  wire sck,
    input  wire mosi,
    output wire miso
);
    spi_slave u_spi (
        .sck(sck),
        .cs(cs),
        .mosi(mosi),
        .miso(miso)
    );
endmodule
