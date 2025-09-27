module top (
    input  wire clk,     // 12 MHz clock input
    output reg led,       // LED output
    input wire in
);

    reg state;

    always @(posedge clk) begin
        state <= in;
        led <= state;
    end

endmodule
