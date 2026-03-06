// Benchmark "netlist" written by ABC on Wed Sep 24 21:05:45 2025

module netlist ( 
    ys__n0, ys__n1, ys__n3, ys__n4, ys__n8, ys__n9, ys__n16, ys__n17,
    ys__n24, ys__n25, ys__n32, ys__n33, ys__n39, ys__n40, ys__n47, ys__n48,
    ys__n2, ys__n7, ys__n15, ys__n23, ys__n31, ys__n38, ys__n46, ys__n54,
    ys__n57  );
  input  ys__n0, ys__n1, ys__n3, ys__n4, ys__n8, ys__n9, ys__n16,
    ys__n17, ys__n24, ys__n25, ys__n32, ys__n33, ys__n39, ys__n40, ys__n47,
    ys__n48;
  output ys__n2, ys__n7, ys__n15, ys__n23, ys__n31, ys__n38, ys__n46, ys__n54,
    ys__n57;
  wire new_new_n26_, new_new_n27_, new_new_n28_, new_new_n29_, new_new_n30_,
    new_new_n31_, new_new_n32_, new_new_n33_, new_new_n34_, new_new_n35_,
    new_new_n37_, new_new_n38_, new_new_n40_, new_new_n41_, new_new_n42_,
    new_new_n44_, new_new_n45_, new_new_n46_, new_new_n47_, new_new_n48_,
    new_new_n50_, new_new_n51_, new_new_n53_, new_new_n54_, new_new_n55_,
    new_new_n56_, new_new_n58_, new_new_n59_, new_new_n60_, new_new_n62_,
    new_new_n63_, new_new_n64_;
  INV_X1    g00(.A(ys__n0), .ZN(new_new_n26_));
  INV_X1    g01(.A(ys__n1), .ZN(new_new_n27_));
  INV_X1    g02(.A(ys__n3), .ZN(new_new_n28_));
  INV_X1    g03(.A(ys__n4), .ZN(new_new_n29_));
  INV_X1    g04(.A(ys__n8), .ZN(new_new_n30_));
  INV_X1    g05(.A(ys__n9), .ZN(new_new_n31_));
  INV_X1    g06(.A(ys__n24), .ZN(new_new_n32_));
  INV_X1    g07(.A(ys__n25), .ZN(new_new_n33_));
  INV_X1    g08(.A(ys__n47), .ZN(new_new_n34_));
  INV_X1    g09(.A(ys__n48), .ZN(new_new_n35_));
  OAI22_X1  g10(.A1(ys__n0), .A2(new_new_n27_), .B1(new_new_n26_), .B2(ys__n1), .ZN(ys__n2));
  NOR2_X1   g11(.A1(new_new_n26_), .A2(new_new_n27_), .ZN(new_new_n37_));
  AOI22_X1  g12(.A1(new_new_n28_), .A2(ys__n4), .B1(ys__n3), .B2(new_new_n29_), .ZN(new_new_n38_));
  XNOR2_X1  g13(.A(new_new_n37_), .B(new_new_n38_), .ZN(ys__n7));
  OAI21_X1  g14(.A(new_new_n37_), .B1(ys__n3), .B2(ys__n4), .ZN(new_new_n40_));
  OAI21_X1  g15(.A(new_new_n40_), .B1(new_new_n28_), .B2(new_new_n29_), .ZN(new_new_n41_));
  AOI22_X1  g16(.A1(new_new_n30_), .A2(ys__n9), .B1(ys__n8), .B2(new_new_n31_), .ZN(new_new_n42_));
  XNOR2_X1  g17(.A(new_new_n41_), .B(new_new_n42_), .ZN(ys__n15));
  OAI21_X1  g18(.A(new_new_n41_), .B1(ys__n8), .B2(ys__n9), .ZN(new_new_n44_));
  OAI21_X1  g19(.A(new_new_n44_), .B1(new_new_n30_), .B2(new_new_n31_), .ZN(new_new_n45_));
  NOR2_X1   g20(.A1(ys__n16), .A2(ys__n17), .ZN(new_new_n46_));
  INV_X1    g21(.A(new_new_n46_), .ZN(new_new_n47_));
  AOI21_X1  g22(.A(new_new_n46_), .B1(ys__n16), .B2(ys__n17), .ZN(new_new_n48_));
  XOR2_X1   g23(.A(new_new_n45_), .B(new_new_n48_), .Z(ys__n23));
  AOI22_X1  g24(.A1(ys__n16), .A2(ys__n17), .B1(new_new_n45_), .B2(new_new_n47_), .ZN(new_new_n50_));
  OAI22_X1  g25(.A1(new_new_n32_), .A2(new_new_n33_), .B1(ys__n24), .B2(ys__n25), .ZN(new_new_n51_));
  XOR2_X1   g26(.A(new_new_n50_), .B(new_new_n51_), .Z(ys__n31));
  OAI22_X1  g27(.A1(new_new_n32_), .A2(new_new_n33_), .B1(new_new_n50_), .B2(new_new_n51_), .ZN(new_new_n53_));
  NOR2_X1   g28(.A1(ys__n32), .A2(ys__n33), .ZN(new_new_n54_));
  INV_X1    g29(.A(new_new_n54_), .ZN(new_new_n55_));
  AOI21_X1  g30(.A(new_new_n54_), .B1(ys__n32), .B2(ys__n33), .ZN(new_new_n56_));
  XOR2_X1   g31(.A(new_new_n53_), .B(new_new_n56_), .Z(ys__n38));
  AOI22_X1  g32(.A1(ys__n32), .A2(ys__n33), .B1(new_new_n53_), .B2(new_new_n55_), .ZN(new_new_n58_));
  NOR2_X1   g33(.A1(ys__n39), .A2(ys__n40), .ZN(new_new_n59_));
  AOI21_X1  g34(.A(new_new_n59_), .B1(ys__n39), .B2(ys__n40), .ZN(new_new_n60_));
  XNOR2_X1  g35(.A(new_new_n58_), .B(new_new_n60_), .ZN(ys__n46));
  NOR2_X1   g36(.A1(new_new_n58_), .A2(new_new_n59_), .ZN(new_new_n62_));
  AOI21_X1  g37(.A(new_new_n62_), .B1(ys__n39), .B2(ys__n40), .ZN(new_new_n63_));
  OAI22_X1  g38(.A1(new_new_n34_), .A2(new_new_n35_), .B1(ys__n47), .B2(ys__n48), .ZN(new_new_n64_));
  XOR2_X1   g39(.A(new_new_n63_), .B(new_new_n64_), .Z(ys__n54));
  OAI22_X1  g40(.A1(new_new_n34_), .A2(new_new_n35_), .B1(new_new_n63_), .B2(new_new_n64_), .ZN(ys__n57));
endmodule


