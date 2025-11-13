`timescale 1ns/1ps
`celldefine
module AND2_X1 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 & A2);
endmodule
`endcelldefine // AND2_X1

`timescale 1ns/1ps
`celldefine
module AND2_X2 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 & A2);
endmodule
`endcelldefine // AND2_X2

`timescale 1ns/1ps
`celldefine
module AND2_X4 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 & A2);
endmodule
`endcelldefine // AND2_X4

`timescale 1ns/1ps
`celldefine
module AND3_X1 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 & A2 & A3);
endmodule
`endcelldefine // AND3_X1

`timescale 1ns/1ps
`celldefine
module AND3_X2 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 & A2 & A3);
endmodule
`endcelldefine // AND3_X2

`timescale 1ns/1ps
`celldefine
module AND3_X4 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 & A2 & A3);
endmodule
`endcelldefine // AND3_X4

`timescale 1ns/1ps
`celldefine
module AND4_X1 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 & A2 & A3 & A4);   
endmodule
`endcelldefine // AND4_X1

`timescale 1ns/1ps
`celldefine
module AND4_X2 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 & A2 & A3 & A4);
endmodule
`endcelldefine // AND4_X2

`timescale 1ns/1ps
`celldefine
module AND4_X4 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 & A2 & A3 & A4);
endmodule
`endcelldefine // AND4_X4

`timescale 1ns/1ps
`celldefine
module AOI211_X1 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;  
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI211_X1

`timescale 1ns/1ps
`celldefine
module AOI211_X2 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;  
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI211_X2

`timescale 1ns/1ps
`celldefine
module AOI211_X4 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;  
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI211_X4

`timescale 1ns/1ps
`celldefine
module AOI21_X1 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B; 
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine // AOI21_X1

`timescale 1ns/1ps
`celldefine
module AOI21_X2 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B; 
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine // AOI21_X2

`timescale 1ns/1ps
`celldefine
module AOI21_X4 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B; 
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine // AOI21_X4

`timescale 1ns/1ps
`celldefine
module AOI221_X1 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B; 
   wire   C;  
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI221_X1

`timescale 1ns/1ps
`celldefine
module AOI221_X2 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B; 
   wire   C;  
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI221_X2

`timescale 1ns/1ps
`celldefine
module AOI221_X4 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B; 
   wire   C;  
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI221_X4

`timescale 1ns/1ps
`celldefine
module AOI222_X1 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B; 
   wire   C;  
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI222_X1

`timescale 1ns/1ps
`celldefine
module AOI222_X2 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B; 
   wire   C;  
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI222_X2

`timescale 1ns/1ps
`celldefine
module AOI222_X4 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B; 
   wire   C;  
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign C = (C1 & C2);
   assign ZN = ~(A|B|C);
endmodule
`endcelldefine // AOI222_X4

`timescale 1ns/1ps
`celldefine
module AOI22_X1 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine // AOI22_X1

`timescale 1ns/1ps
`celldefine
module AOI22_X2 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine // AOI22_X2

`timescale 1ns/1ps
`celldefine
module AOI22_X4 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1 & A2);
   assign B = (B1 & B2);
   assign ZN = ~(A|B);
endmodule
`endcelldefine

`timescale 1ns/1ps
`celldefine
module BUF_X1 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X1

`timescale 1ns/1ps
`celldefine
module BUF_X2 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X2

`timescale 1ns/1ps
`celldefine
module BUF_X4 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X4

`timescale 1ns/1ps
`celldefine
module BUF_X8 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X8

`timescale 1ns/1ps
`celldefine
module BUF_X16 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X16

`timescale 1ns/1ps
`celldefine
module BUF_X32 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // BUF_X32

`timescale 1ns/1ps
`celldefine
module CLKBUF_X1 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // CLKBUF_X1

`timescale 1ns/1ps
`celldefine
module CLKBUF_X2 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // CLKBUF_X2

`timescale 1ns/1ps
`celldefine
module CLKBUF_X3 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // CLKBUF_X3

`timescale 1ns/1ps
`celldefine
module CLKBUF_X4 (A, Z);
   input A;
   output Z;
   assign Z = (A);
endmodule
`endcelldefine // CLKBUF_X4

`timescale 1ns/1ps
`celldefine
module DFF_X1 (CK, D, Q, QN);
   input CK;
   input D;
   output Q;
   output QN;   
   always @(posedge CK) begin
      Q <= D;
      QN <= ~D;
   end
endmodule
`endcelldefine // DFF_X1

`timescale 1ns/1ps
`celldefine
module DFF_X2 (CK, D, Q, QN);
   input CK;
   input D;
   output Q;
   output QN;
   always @(posedge CK) begin
      Q <= D;
      QN <= ~D;
   end
endmodule
`endcelldefine // DFF_X2

`timescale 1ns/1ps
`celldefine
module DFFR_X1 (CK, D, RN, Q, QN);
   input CK;
   input D;
   input RN;
   output Q;
   output QN;
   always @(posedge CK or negedge RN)
     if (RN==1'b0) 
       Q <= 0;
     else 
       Q <= D;   
   assign QN = ~Q;
endmodule
`endcelldefine // DFF_X1

`timescale 1ns/1ps
`celldefine
module DFFR_X2 (CK, D, RN, Q, QN);
   input CK;
   input D;
   input RN;
   output Q;
   output QN;
   always @(posedge CK or negedge RN)
     if (RN==1'b0) 
       Q <= 0;
     else 
       Q <= D;   
   assign QN = ~Q;
endmodule
`endcelldefine // DFF_X2

`timescale 1ns/1ps
`celldefine
module DFFS_X1 (D, SN, CK, Q, QN);
   input D;
   input SN;
   input CK;
   output Q;
   output QN;
   always @(posedge CK or negedge SN)
     if (SN==1'b0) 
       Q <= 1;
     else 
       Q <= D;   
   assign QN = ~Q;
endmodule
`endcelldefine

`timescale 1ns/1ps
`celldefine
module DFFS_X2 (D, SN, CK, Q, QN);
   input D;
   input SN;
   input CK;
   output Q;
   output QN;
   always @(posedge CK or negedge SN)
     if (SN==1'b0) 
       Q <= 1;
     else 
       Q <= D;   
   assign QN = ~Q;
endmodule
`endcelldefine

`timescale 1ns/1ps
`celldefine
module HA_X1 (A, B, CO, S);
   input A;
   input B;
   output CO;
   output S;
   assign S = A ^ B;  // Dataflow expression for sum
   assign CO = A & B;  // Dataflow expression for carry
endmodule
`endcelldefine // HA_X1

`timescale 1ns/1ps
`celldefine
module FA_X1 (A, B, CI, CO, S);
   input A;
   input B;
   input CI;
   output CO;
   output S;
   assign S  = (A ^ B) ^ CI;
   assign CO = (A & B) | (A & CI) | (B & CI);
endmodule
`endcelldefine

`timescale 1ns/1ps
`celldefine
module INV_X1 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X1

`timescale 1ns/1ps
`celldefine
module INV_X16 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X16

`timescale 1ns/1ps
`celldefine
module INV_X2 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X2

`timescale 1ns/1ps
`celldefine
module INV_X32 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X32

`timescale 1ns/1ps
`celldefine
module INV_X4 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X4

`timescale 1ns/1ps
`celldefine
module INV_X8 (A, ZN);
   input A;
   output ZN;
   assign ZN = ~A;
endmodule
`endcelldefine // INV_X8

`timescale 1ns/1ps
`celldefine
module LOGIC0_X1 (Z);
   output Z;
   assign Z = 0;
endmodule
`endcelldefine // LOGIC0_X1

`timescale 1ns/1ps
`celldefine
module LOGIC1_X1 (Z);
   output Z;
   assign Z = 1;
endmodule
`endcelldefine // LOGIC1_X1

`timescale 1ns/1ps
`celldefine
module MUX2_X1 (A, B, S, Z);
   input A, B, S;
   output Z;
   
   assign Z = S ? B : A;
endmodule
`endcelldefine // MUX2_X1

`timescale 1ns/1ps
`celldefine
module MUX2_X2 (A, B, S, Z);
   input A, B, S;
   output Z;
   
   assign Z = S ? B : A;
endmodule
`endcelldefine // MUX2_X2

`timescale 1ns/1ps
`celldefine
module NAND2_X1 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~(A1 & A2);   
endmodule
`endcelldefine // NAND2_X1

`timescale 1ns/1ps
`celldefine
module NAND2_X2 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~(A1 & A2);   
endmodule
`endcelldefine // NAND2_X2

`timescale 1ns/1ps
`celldefine
module NAND2_X4 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~(A1 & A2);   
endmodule
`endcelldefine // NAND2_X4

`timescale 1ns/1ps
`celldefine
module NAND3_X1 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 & A2 & A3);
endmodule
`endcelldefine // NAND3_X1

`timescale 1ns/1ps
`celldefine
module NAND3_X2 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 & A2 & A3);
endmodule
`endcelldefine // NAND3_X2

`timescale 1ns/1ps
`celldefine
module NAND3_X4 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 & A2 & A3);
endmodule
`endcelldefine // NAND3_X4

`timescale 1ns/1ps
`celldefine
module NAND4_X1 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = ~(A1 & A2 & A3 & A4);
endmodule
`endcelldefine // NAND4_X1

`timescale 1ns/1ps
`celldefine
module NAND4_X2 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = ~(A1 & A2 & A3 & A4);
endmodule
`endcelldefine // NAND4_X2

`timescale 1ns/1ps
`celldefine
module NAND4_X4 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;   
   assign ZN = ~(A1 & A2 & A3 & A4);
endmodule
`endcelldefine // NAND4_X4

`timescale 1ns/1ps
`celldefine
module NOR2_X1 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~(A1 | A2);
endmodule
`endcelldefine // NOR2_X1

`timescale 1ns/1ps
`celldefine
module NOR2_X2 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~ (A1 | A2);
endmodule
`endcelldefine // NOR2_X2

`timescale 1ns/1ps
`celldefine
module NOR2_X4 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = ~(A1 | A2);
endmodule
`endcelldefine // NOR2_X4

`timescale 1ns/1ps
`celldefine
module NOR3_X1 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 | A2 | A3);
endmodule
`endcelldefine // NOR3_X1

`timescale 1ns/1ps
`celldefine
module NOR3_X2 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 | A2 | A3);
endmodule
`endcelldefine // NOR3_X2

`timescale 1ns/1ps
`celldefine
module NOR3_X4 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = ~(A1 | A2 | A3);   
endmodule
`endcelldefine // NOR3_X4

`timescale 1ns/1ps
`celldefine
module NOR4_X1 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = ~(A1 | A2 | A3 | A4);
endmodule
`endcelldefine // NOR4_X1

`timescale 1ns/1ps
`celldefine
module NOR4_X2 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = ~(A1 | A2 | A3 | A4);
endmodule
`endcelldefine // NOR4_X2

`timescale 1ns/1ps
`celldefine
module NOR4_X4 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = ~(A1 | A2 | A3 | A4);
endmodule
`endcelldefine // NOR4_X4

`timescale 1ns/1ps
`celldefine
module OAI211_X1 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI211_X1

`timescale 1ns/1ps
`celldefine
module OAI211_X2 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI211_X2

`timescale 1ns/1ps
`celldefine
module OAI211_X4 (A, B, C1, C2, ZN);
   input A;
   input B;
   input C1;
   input C2;
   output ZN;
   wire   C;
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI211_X4

`timescale 1ns/1ps
`celldefine
module OAI21_X1 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B;   
   assign B = (B1|B2);
   assign ZN = ~(A & B);
endmodule
`endcelldefine // OAI21_X1

`timescale 1ns/1ps
`celldefine
module OAI21_X2 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B;   
   assign B = (B1|B2);
   assign ZN = ~(A & B);   
endmodule
`endcelldefine // OAI21_X2

`timescale 1ns/1ps
`celldefine
module OAI21_X4 (A, B1, B2, ZN);
   input A;
   input B1;
   input B2;
   output ZN;
   wire   B;   
   assign B = (B1|B2);
   assign ZN = ~(A & B);
endmodule
`endcelldefine // OAI21_X4

`timescale 1ns/1ps
`celldefine
module OAI221_X1 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B;
   wire   C;
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI221_X1

`timescale 1ns/1ps
`celldefine
module OAI221_X2 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B;
   wire   C;
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI221_X2

`timescale 1ns/1ps
`celldefine
module OAI221_X4 (A, B1, B2, C1, C2, ZN);
   input A;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   B;
   wire   C;
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI221_X4

`timescale 1ns/1ps
`celldefine
module OAI222_X1 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B;
   wire   C;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI222_X1

`timescale 1ns/1ps
`celldefine
module OAI222_X2 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B;
   wire   C;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI222_X2

`timescale 1ns/1ps
`celldefine
module OAI222_X4 (A1, A2, B1, B2, C1, C2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   input C1;
   input C2;
   output ZN;
   wire   A;
   wire   B;
   wire   C;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign C = (C1|C2);
   assign ZN = ~(A & B & C);
endmodule
`endcelldefine // OAI222_X4

`timescale 1ns/1ps
`celldefine
module OAI22_X1 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign ZN = ~(A & B);   
endmodule
`endcelldefine // OAI22_X1

`timescale 1ns/1ps
`celldefine
module OAI22_X2 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign ZN = ~(A & B);
endmodule
`endcelldefine // OAI22_X2

`timescale 1ns/1ps
`celldefine
module OAI22_X4 (A1, A2, B1, B2, ZN);
   input A1;
   input A2;
   input B1;
   input B2;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1|A2);
   assign B = (B1|B2);
   assign ZN = ~(A & B);
endmodule
`endcelldefine // OAI22_X4

`timescale 1ns/1ps
`celldefine
module OAI33_X1 (A1, A2, A3, B1, B2, B3, ZN);
   input A1;
   input A2;
   input A3;
   input B1;
   input B2;
   input B3;
   output ZN;
   wire   A;
   wire   B;
   assign A = (A1|A2|A3);
   assign B = (B1|B2|B3);
   assign ZN = ~(A & B);
endmodule
`endcelldefine // OAI33_X1

`timescale 1ns/1ps
`celldefine
module OR2_X1 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 | A2);
endmodule
`endcelldefine // OR2_X1

`timescale 1ns/1ps
`celldefine
module OR2_X2 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 | A2);
endmodule
`endcelldefine // OR2_X2

`timescale 1ns/1ps
`celldefine
module OR2_X4 (A1, A2, ZN);
   input A1;
   input A2;
   output ZN;
   assign ZN = (A1 | A2);
endmodule
`endcelldefine // OR2_X4

`timescale 1ns/1ps
`celldefine
module OR3_X1 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 | A2 | A3);
endmodule
`endcelldefine // OR3_X1

`timescale 1ns/1ps
`celldefine
module OR3_X2 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 | A2 | A3);
endmodule
`endcelldefine // OR3_X2

`timescale 1ns/1ps
`celldefine
module OR3_X4 (A1, A2, A3, ZN);
   input A1;
   input A2;
   input A3;
   output ZN;
   assign ZN = (A1 | A2 | A3);      
endmodule
`endcelldefine // OR3_X4

`timescale 1ns/1ps
`celldefine
module OR4_X1 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 | A2 | A3 | A4);   
endmodule
`endcelldefine // OR4_X1

`timescale 1ns/1ps
`celldefine
module OR4_X2 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 | A2 | A3 | A4);
endmodule
`endcelldefine // OR4_X2

`timescale 1ns/1ps
`celldefine
module OR4_X4 (A1, A2, A3, A4, ZN);
   input A1;
   input A2;
   input A3;
   input A4;
   output ZN;
   assign ZN = (A1 | A2 | A3 | A4);   
endmodule
`endcelldefine // OR4_X4

`timescale 1ns/1ps
`celldefine
module XNOR2_X1 (A, B, ZN);
   input A;
   input B;
   output ZN;
   assign ZN = (A ^~ B);
endmodule
`endcelldefine // XNOR_X1

`timescale 1ns/1ps
`celldefine
module XNOR2_X2 (A, B, ZN);
   input A;
   input B;
   output ZN;
   assign ZN = (A ^~ B);
endmodule
`endcelldefine // XNOR_X2

`timescale 1ns/1ps
`celldefine
module XNOR2_X4 (A, B, ZN);
   input A;
   input B;
   output ZN;
   assign ZN = (A ^~ B);
endmodule
`endcelldefine // XNOR_X4

`timescale 1ns/1ps
`celldefine
module XOR2_X1 (A, B, Z);
   input A;
   input B;
   output Z;
   assign Z = (A ^ B);
endmodule
`endcelldefine // XOR2_X1

`timescale 1ns/1ps
`celldefine
module XOR2_X2 (A, B, Z);
   input A;
   input B;
   output Z;
   assign Z = (A ^ B);
endmodule
`endcelldefine // XOR2_X2

`timescale 1ns/1ps
`celldefine
module DFFRS_X1 (D, SN, RN, CK, Q, QN);
   input D;
   input SN;
   input RN;
   input CK;
   output Q;
   output QN;
   always @(posedge CK or negedge SN  or negedge RN)
      if (SN==1'b0) 
       Q <= 1;
      else if (RN==1'b0) 
       Q <= 0;
      else 
       Q <= D;   
   assign QN = ~Q;
endmodule
`endcelldefine
