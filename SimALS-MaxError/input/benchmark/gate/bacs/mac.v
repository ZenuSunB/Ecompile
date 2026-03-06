// Benchmark "netlist" written by ABC on Wed Sep 24 21:05:45 2025

module netlist ( 
    ys__n0, ys__n1, ys__n3, ys__n4, ys__n7, ys__n10, ys__n13, ys__n17,
    ys__n22, ys__n28, ys__n38, ys__n43,
    ys__n12, ys__n27, ys__n48, ys__n71, ys__n87, ys__n102, ys__n107,
    ys__n108  );
  input  ys__n0, ys__n1, ys__n3, ys__n4, ys__n7, ys__n10, ys__n13,
    ys__n17, ys__n22, ys__n28, ys__n38, ys__n43;
  output ys__n12, ys__n27, ys__n48, ys__n71, ys__n87, ys__n102, ys__n107,
    ys__n108;
  wire new_new_n21_, new_new_n22_, new_new_n23_, new_new_n24_, new_new_n25_,
    new_new_n26_, new_new_n27_, new_new_n28_, new_new_n29_, new_new_n30_,
    new_new_n31_, new_new_n32_, new_new_n33_, new_new_n34_, new_new_n35_,
    new_new_n36_, new_new_n37_, new_new_n38_, new_new_n40_, new_new_n41_,
    new_new_n42_, new_new_n43_, new_new_n44_, new_new_n45_, new_new_n46_,
    new_new_n47_, new_new_n48_, new_new_n49_, new_new_n51_, new_new_n52_,
    new_new_n53_, new_new_n54_, new_new_n55_, new_new_n56_, new_new_n57_,
    new_new_n58_, new_new_n59_, new_new_n60_, new_new_n61_, new_new_n62_,
    new_new_n63_, new_new_n64_, new_new_n65_, new_new_n66_, new_new_n67_,
    new_new_n69_, new_new_n70_, new_new_n71_, new_new_n72_, new_new_n73_,
    new_new_n74_, new_new_n75_, new_new_n76_, new_new_n77_, new_new_n78_,
    new_new_n79_, new_new_n80_, new_new_n81_, new_new_n82_, new_new_n83_,
    new_new_n84_, new_new_n86_, new_new_n87_, new_new_n88_, new_new_n89_,
    new_new_n90_, new_new_n91_, new_new_n92_, new_new_n93_, new_new_n94_,
    new_new_n95_, new_new_n96_, new_new_n97_, new_new_n99_, new_new_n100_,
    new_new_n101_, new_new_n102_, new_new_n103_, new_new_n104_,
    new_new_n105_, new_new_n106_, new_new_n108_, new_new_n109_;
  INV_X1    g00(.A(ys__n0), .ZN(new_new_n21_));
  INV_X1    g01(.A(ys__n1), .ZN(new_new_n22_));
  INV_X1    g02(.A(ys__n3), .ZN(new_new_n23_));
  INV_X1    g03(.A(ys__n4), .ZN(new_new_n24_));
  INV_X1    g04(.A(ys__n10), .ZN(new_new_n25_));
  INV_X1    g05(.A(ys__n13), .ZN(new_new_n26_));
  INV_X1    g06(.A(ys__n17), .ZN(new_new_n27_));
  INV_X1    g07(.A(ys__n28), .ZN(new_new_n28_));
  NOR2_X1   g08(.A1(new_new_n21_), .A2(new_new_n24_), .ZN(new_new_n29_));
  INV_X1    g09(.A(new_new_n29_), .ZN(new_new_n30_));
  NOR2_X1   g10(.A1(new_new_n25_), .A2(new_new_n30_), .ZN(new_new_n31_));
  NOR2_X1   g11(.A1(new_new_n23_), .A2(new_new_n24_), .ZN(new_new_n32_));
  NOR2_X1   g12(.A1(new_new_n21_), .A2(new_new_n22_), .ZN(new_new_n33_));
  NAND2_X1  g13(.A1(new_new_n32_), .A2(new_new_n33_), .ZN(new_new_n34_));
  OAI21_X1  g14(.A(new_new_n34_), .B1(new_new_n32_), .B2(new_new_n33_), .ZN(new_new_n35_));
  INV_X1    g15(.A(new_new_n35_), .ZN(new_new_n36_));
  XOR2_X1   g16(.A(ys__n7), .B(new_new_n35_), .Z(new_new_n37_));
  INV_X1    g17(.A(new_new_n37_), .ZN(new_new_n38_));
  XNOR2_X1  g18(.A(new_new_n31_), .B(new_new_n37_), .ZN(ys__n12));
  AOI22_X1  g19(.A1(new_new_n31_), .A2(new_new_n38_), .B1(ys__n7), .B2(new_new_n36_), .ZN(new_new_n40_));
  NOR2_X1   g20(.A1(new_new_n24_), .A2(new_new_n27_), .ZN(new_new_n41_));
  NOR2_X1   g21(.A1(new_new_n22_), .A2(new_new_n23_), .ZN(new_new_n42_));
  NOR2_X1   g22(.A1(new_new_n21_), .A2(new_new_n26_), .ZN(new_new_n43_));
  XOR2_X1   g23(.A(new_new_n42_), .B(new_new_n43_), .Z(new_new_n44_));
  XNOR2_X1  g24(.A(new_new_n41_), .B(new_new_n44_), .ZN(new_new_n45_));
  NOR2_X1   g25(.A1(new_new_n34_), .A2(new_new_n45_), .ZN(new_new_n46_));
  AOI21_X1  g26(.A(new_new_n46_), .B1(new_new_n34_), .B2(new_new_n45_), .ZN(new_new_n47_));
  NAND2_X1  g27(.A1(ys__n22), .A2(new_new_n47_), .ZN(new_new_n48_));
  OAI21_X1  g28(.A(new_new_n48_), .B1(ys__n22), .B2(new_new_n47_), .ZN(new_new_n49_));
  XOR2_X1   g29(.A(new_new_n40_), .B(new_new_n49_), .Z(ys__n27));
  OAI21_X1  g30(.A(new_new_n48_), .B1(new_new_n40_), .B2(new_new_n49_), .ZN(new_new_n51_));
  NAND2_X1  g31(.A1(ys__n4), .A2(ys__n38), .ZN(new_new_n52_));
  AOI22_X1  g32(.A1(new_new_n42_), .A2(new_new_n43_), .B1(new_new_n41_), .B2(new_new_n44_), .ZN(new_new_n53_));
  NAND2_X1  g33(.A1(ys__n1), .A2(ys__n17), .ZN(new_new_n54_));
  NOR2_X1   g34(.A1(new_new_n23_), .A2(new_new_n26_), .ZN(new_new_n55_));
  NOR2_X1   g35(.A1(new_new_n21_), .A2(new_new_n28_), .ZN(new_new_n56_));
  XNOR2_X1  g36(.A(new_new_n55_), .B(new_new_n56_), .ZN(new_new_n57_));
  NOR2_X1   g37(.A1(new_new_n54_), .A2(new_new_n57_), .ZN(new_new_n58_));
  AOI21_X1  g38(.A(new_new_n58_), .B1(new_new_n54_), .B2(new_new_n57_), .ZN(new_new_n59_));
  INV_X1    g39(.A(new_new_n59_), .ZN(new_new_n60_));
  XOR2_X1   g40(.A(new_new_n53_), .B(new_new_n59_), .Z(new_new_n61_));
  XOR2_X1   g41(.A(new_new_n52_), .B(new_new_n61_), .Z(new_new_n62_));
  NAND2_X1  g42(.A1(new_new_n46_), .A2(new_new_n62_), .ZN(new_new_n63_));
  OAI21_X1  g43(.A(new_new_n63_), .B1(new_new_n46_), .B2(new_new_n62_), .ZN(new_new_n64_));
  INV_X1    g44(.A(new_new_n64_), .ZN(new_new_n65_));
  NAND2_X1  g45(.A1(ys__n43), .A2(new_new_n65_), .ZN(new_new_n66_));
  OAI21_X1  g46(.A(new_new_n66_), .B1(ys__n43), .B2(new_new_n65_), .ZN(new_new_n67_));
  XNOR2_X1  g47(.A(new_new_n51_), .B(new_new_n67_), .ZN(ys__n48));
  OR3_X1    g48(.A1(new_new_n49_), .A2(new_new_n67_), .A3(new_new_n40_), .ZN(new_new_n69_));
  OAI211_X1 g49(.A(new_new_n66_), .B(new_new_n69_), .C1(new_new_n48_), .C2(new_new_n67_), .ZN(new_new_n70_));
  OAI22_X1  g50(.A1(new_new_n53_), .A2(new_new_n60_), .B1(new_new_n52_), .B2(new_new_n61_), .ZN(new_new_n71_));
  NAND2_X1  g51(.A1(ys__n1), .A2(ys__n38), .ZN(new_new_n72_));
  AOI21_X1  g52(.A(new_new_n58_), .B1(new_new_n55_), .B2(new_new_n56_), .ZN(new_new_n73_));
  NOR2_X1   g53(.A1(new_new_n26_), .A2(new_new_n27_), .ZN(new_new_n74_));
  NOR2_X1   g54(.A1(new_new_n23_), .A2(new_new_n28_), .ZN(new_new_n75_));
  NAND2_X1  g55(.A1(new_new_n74_), .A2(new_new_n75_), .ZN(new_new_n76_));
  INV_X1    g56(.A(new_new_n76_), .ZN(new_new_n77_));
  OAI21_X1  g57(.A(new_new_n76_), .B1(new_new_n74_), .B2(new_new_n75_), .ZN(new_new_n78_));
  XNOR2_X1  g58(.A(new_new_n73_), .B(new_new_n78_), .ZN(new_new_n79_));
  XOR2_X1   g59(.A(new_new_n72_), .B(new_new_n79_), .Z(new_new_n80_));
  NAND2_X1  g60(.A1(new_new_n71_), .A2(new_new_n80_), .ZN(new_new_n81_));
  OAI21_X1  g61(.A(new_new_n81_), .B1(new_new_n71_), .B2(new_new_n80_), .ZN(new_new_n82_));
  NOR2_X1   g62(.A1(new_new_n63_), .A2(new_new_n82_), .ZN(new_new_n83_));
  AOI21_X1  g63(.A(new_new_n83_), .B1(new_new_n63_), .B2(new_new_n82_), .ZN(new_new_n84_));
  XOR2_X1   g64(.A(new_new_n70_), .B(new_new_n84_), .Z(ys__n71));
  NAND2_X1  g65(.A1(new_new_n70_), .A2(new_new_n84_), .ZN(new_new_n86_));
  AOI21_X1  g66(.A(new_new_n83_), .B1(new_new_n71_), .B2(new_new_n80_), .ZN(new_new_n87_));
  OAI22_X1  g67(.A1(new_new_n72_), .A2(new_new_n79_), .B1(new_new_n73_), .B2(new_new_n78_), .ZN(new_new_n88_));
  INV_X1    g68(.A(new_new_n88_), .ZN(new_new_n89_));
  NAND2_X1  g69(.A1(ys__n13), .A2(ys__n38), .ZN(new_new_n90_));
  NOR2_X1   g70(.A1(new_new_n27_), .A2(new_new_n28_), .ZN(new_new_n91_));
  XOR2_X1   g71(.A(new_new_n76_), .B(new_new_n91_), .Z(new_new_n92_));
  NOR2_X1   g72(.A1(new_new_n90_), .A2(new_new_n92_), .ZN(new_new_n93_));
  AOI21_X1  g73(.A(new_new_n93_), .B1(new_new_n90_), .B2(new_new_n92_), .ZN(new_new_n94_));
  INV_X1    g74(.A(new_new_n94_), .ZN(new_new_n95_));
  AOI22_X1  g75(.A1(new_new_n88_), .A2(new_new_n95_), .B1(new_new_n89_), .B2(new_new_n94_), .ZN(new_new_n96_));
  XOR2_X1   g76(.A(new_new_n87_), .B(new_new_n96_), .Z(new_new_n97_));
  XNOR2_X1  g77(.A(new_new_n86_), .B(new_new_n97_), .ZN(ys__n87));
  NAND3_X1  g78(.A1(new_new_n84_), .A2(new_new_n97_), .A3(new_new_n70_), .ZN(new_new_n99_));
  OR3_X1    g79(.A1(new_new_n82_), .A2(new_new_n96_), .A3(new_new_n63_), .ZN(new_new_n100_));
  OAI221_X1 g80(.A(new_new_n100_), .B1(new_new_n89_), .B2(new_new_n95_), .C1(new_new_n81_), .C2(new_new_n96_), .ZN(new_new_n101_));
  AOI21_X1  g81(.A(new_new_n93_), .B1(new_new_n77_), .B2(new_new_n91_), .ZN(new_new_n102_));
  NAND2_X1  g82(.A1(ys__n28), .A2(ys__n38), .ZN(new_new_n103_));
  NOR2_X1   g83(.A1(new_new_n102_), .A2(new_new_n103_), .ZN(new_new_n104_));
  AOI21_X1  g84(.A(new_new_n104_), .B1(new_new_n102_), .B2(new_new_n103_), .ZN(new_new_n105_));
  XNOR2_X1  g85(.A(new_new_n101_), .B(new_new_n105_), .ZN(new_new_n106_));
  XOR2_X1   g86(.A(new_new_n99_), .B(new_new_n106_), .Z(ys__n102));
  NOR2_X1   g87(.A1(new_new_n99_), .A2(new_new_n106_), .ZN(new_new_n108_));
  AOI21_X1  g88(.A(new_new_n104_), .B1(new_new_n101_), .B2(new_new_n105_), .ZN(new_new_n109_));
  XNOR2_X1  g89(.A(new_new_n108_), .B(new_new_n109_), .ZN(ys__n107));
  OAI22_X1  g90(.A1(new_new_n25_), .A2(new_new_n29_), .B1(ys__n10), .B2(new_new_n30_), .ZN(ys__n108));
endmodule


