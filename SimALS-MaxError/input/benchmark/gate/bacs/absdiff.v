// Benchmark "netlist" written by ABC on Wed Sep 24 21:05:45 2025

module netlist ( 
    ys__n0, ys__n1, ys__n3, ys__n4, ys__n7, ys__n8, ys__n11, ys__n12,
    ys__n18, ys__n19, ys__n22, ys__n23, ys__n32, ys__n33, ys__n36, ys__n37,
    ys__n57, ys__n63, ys__n73, ys__n81, ys__n90, ys__n100, ys__n110,
    ys__n111  );
  input  ys__n0, ys__n1, ys__n3, ys__n4, ys__n7, ys__n8, ys__n11,
    ys__n12, ys__n18, ys__n19, ys__n22, ys__n23, ys__n32, ys__n33, ys__n36,
    ys__n37;
  output ys__n57, ys__n63, ys__n73, ys__n81, ys__n90, ys__n100, ys__n110,
    ys__n111;
  wire new_new_n25_, new_new_n26_, new_new_n27_, new_new_n28_, new_new_n29_,
    new_new_n30_, new_new_n31_, new_new_n32_, new_new_n33_, new_new_n34_,
    new_new_n35_, new_new_n36_, new_new_n37_, new_new_n38_, new_new_n39_,
    new_new_n40_, new_new_n41_, new_new_n42_, new_new_n43_, new_new_n44_,
    new_new_n45_, new_new_n46_, new_new_n47_, new_new_n48_, new_new_n49_,
    new_new_n50_, new_new_n51_, new_new_n52_, new_new_n53_, new_new_n54_,
    new_new_n55_, new_new_n56_, new_new_n57_, new_new_n58_, new_new_n59_,
    new_new_n60_, new_new_n61_, new_new_n62_, new_new_n63_, new_new_n64_,
    new_new_n65_, new_new_n66_, new_new_n67_, new_new_n68_, new_new_n69_,
    new_new_n70_, new_new_n72_, new_new_n73_, new_new_n74_, new_new_n75_,
    new_new_n77_, new_new_n78_, new_new_n79_, new_new_n80_, new_new_n82_,
    new_new_n83_, new_new_n84_, new_new_n85_, new_new_n87_, new_new_n88_,
    new_new_n89_, new_new_n90_, new_new_n92_, new_new_n93_, new_new_n94_,
    new_new_n95_, new_new_n96_, new_new_n97_, new_new_n99_, new_new_n100_,
    new_new_n101_, new_new_n102_;
  INV_X1    g00(.A(ys__n0), .ZN(new_new_n25_));
  INV_X1    g01(.A(ys__n1), .ZN(new_new_n26_));
  INV_X1    g02(.A(ys__n3), .ZN(new_new_n27_));
  INV_X1    g03(.A(ys__n4), .ZN(new_new_n28_));
  INV_X1    g04(.A(ys__n7), .ZN(new_new_n29_));
  INV_X1    g05(.A(ys__n11), .ZN(new_new_n30_));
  INV_X1    g06(.A(ys__n19), .ZN(new_new_n31_));
  INV_X1    g07(.A(ys__n22), .ZN(new_new_n32_));
  INV_X1    g08(.A(ys__n32), .ZN(new_new_n33_));
  INV_X1    g09(.A(ys__n33), .ZN(new_new_n34_));
  INV_X1    g10(.A(ys__n36), .ZN(new_new_n35_));
  NOR2_X1   g11(.A1(ys__n3), .A2(new_new_n28_), .ZN(new_new_n36_));
  OAI22_X1  g12(.A1(ys__n0), .A2(ys__n1), .B1(new_new_n25_), .B2(new_new_n26_), .ZN(new_new_n37_));
  INV_X1    g13(.A(new_new_n37_), .ZN(new_new_n38_));
  XOR2_X1   g14(.A(new_new_n36_), .B(new_new_n37_), .Z(new_new_n39_));
  NAND2_X1  g15(.A1(new_new_n32_), .A2(ys__n23), .ZN(new_new_n40_));
  OR2_X1    g16(.A1(new_new_n32_), .A2(ys__n23), .ZN(new_new_n41_));
  NAND2_X1  g17(.A1(new_new_n40_), .A2(new_new_n41_), .ZN(new_new_n42_));
  NAND2_X1  g18(.A1(ys__n18), .A2(new_new_n31_), .ZN(new_new_n43_));
  OAI21_X1  g19(.A(new_new_n43_), .B1(ys__n18), .B2(new_new_n31_), .ZN(new_new_n44_));
  OR2_X1    g20(.A1(new_new_n42_), .A2(new_new_n44_), .ZN(new_new_n45_));
  XOR2_X1   g21(.A(ys__n7), .B(ys__n8), .Z(new_new_n46_));
  NAND2_X1  g22(.A1(new_new_n30_), .A2(ys__n12), .ZN(new_new_n47_));
  OAI21_X1  g23(.A(new_new_n47_), .B1(new_new_n30_), .B2(ys__n12), .ZN(new_new_n48_));
  OR2_X1    g24(.A1(new_new_n46_), .A2(new_new_n48_), .ZN(new_new_n49_));
  OR2_X1    g25(.A1(new_new_n45_), .A2(new_new_n49_), .ZN(new_new_n50_));
  AOI22_X1  g26(.A1(new_new_n33_), .A2(new_new_n34_), .B1(ys__n32), .B2(ys__n33), .ZN(new_new_n51_));
  NAND2_X1  g27(.A1(new_new_n35_), .A2(ys__n37), .ZN(new_new_n52_));
  OR2_X1    g28(.A1(new_new_n35_), .A2(ys__n37), .ZN(new_new_n53_));
  NAND2_X1  g29(.A1(new_new_n52_), .A2(new_new_n53_), .ZN(new_new_n54_));
  OR2_X1    g30(.A1(new_new_n51_), .A2(new_new_n54_), .ZN(new_new_n55_));
  NOR2_X1   g31(.A1(new_new_n27_), .A2(ys__n4), .ZN(new_new_n56_));
  OAI22_X1  g32(.A1(new_new_n25_), .A2(ys__n1), .B1(new_new_n38_), .B2(new_new_n56_), .ZN(new_new_n57_));
  INV_X1    g33(.A(new_new_n57_), .ZN(new_new_n58_));
  OAI222_X1 g34(.A1(ys__n32), .A2(new_new_n34_), .B1(new_new_n51_), .B2(new_new_n52_), .C1(new_new_n55_), .C2(new_new_n58_), .ZN(new_new_n59_));
  INV_X1    g35(.A(new_new_n59_), .ZN(new_new_n60_));
  OAI22_X1  g36(.A1(ys__n18), .A2(new_new_n31_), .B1(new_new_n40_), .B2(new_new_n44_), .ZN(new_new_n61_));
  INV_X1    g37(.A(new_new_n61_), .ZN(new_new_n62_));
  OAI22_X1  g38(.A1(new_new_n46_), .A2(new_new_n47_), .B1(new_new_n29_), .B2(ys__n8), .ZN(new_new_n63_));
  INV_X1    g39(.A(new_new_n63_), .ZN(new_new_n64_));
  OAI221_X1 g40(.A(new_new_n64_), .B1(new_new_n49_), .B2(new_new_n62_), .C1(new_new_n50_), .C2(new_new_n60_), .ZN(new_new_n65_));
  AOI22_X1  g41(.A1(new_new_n27_), .A2(new_new_n28_), .B1(ys__n3), .B2(ys__n4), .ZN(new_new_n66_));
  OR3_X1    g42(.A1(new_new_n38_), .A2(new_new_n66_), .A3(new_new_n55_), .ZN(new_new_n67_));
  OAI21_X1  g43(.A(new_new_n65_), .B1(new_new_n50_), .B2(new_new_n67_), .ZN(new_new_n68_));
  INV_X1    g44(.A(new_new_n68_), .ZN(new_new_n69_));
  XOR2_X1   g45(.A(new_new_n37_), .B(new_new_n56_), .Z(new_new_n70_));
  OAI22_X1  g46(.A1(new_new_n39_), .A2(new_new_n69_), .B1(new_new_n68_), .B2(new_new_n70_), .ZN(ys__n57));
  OAI22_X1  g47(.A1(ys__n0), .A2(new_new_n26_), .B1(new_new_n36_), .B2(new_new_n38_), .ZN(new_new_n72_));
  INV_X1    g48(.A(new_new_n72_), .ZN(new_new_n73_));
  XOR2_X1   g49(.A(new_new_n54_), .B(new_new_n72_), .Z(new_new_n74_));
  XOR2_X1   g50(.A(new_new_n54_), .B(new_new_n57_), .Z(new_new_n75_));
  OAI22_X1  g51(.A1(new_new_n69_), .A2(new_new_n74_), .B1(new_new_n68_), .B2(new_new_n75_), .ZN(ys__n63));
  OAI21_X1  g52(.A(new_new_n53_), .B1(new_new_n54_), .B2(new_new_n73_), .ZN(new_new_n77_));
  XOR2_X1   g53(.A(new_new_n51_), .B(new_new_n77_), .Z(new_new_n78_));
  OAI21_X1  g54(.A(new_new_n52_), .B1(new_new_n54_), .B2(new_new_n58_), .ZN(new_new_n79_));
  XOR2_X1   g55(.A(new_new_n51_), .B(new_new_n79_), .Z(new_new_n80_));
  OAI22_X1  g56(.A1(new_new_n69_), .A2(new_new_n78_), .B1(new_new_n68_), .B2(new_new_n80_), .ZN(ys__n73));
  OAI222_X1 g57(.A1(new_new_n33_), .A2(ys__n33), .B1(new_new_n51_), .B2(new_new_n53_), .C1(new_new_n55_), .C2(new_new_n73_), .ZN(new_new_n82_));
  INV_X1    g58(.A(new_new_n82_), .ZN(new_new_n83_));
  XOR2_X1   g59(.A(new_new_n42_), .B(new_new_n82_), .Z(new_new_n84_));
  XOR2_X1   g60(.A(new_new_n42_), .B(new_new_n59_), .Z(new_new_n85_));
  OAI22_X1  g61(.A1(new_new_n69_), .A2(new_new_n84_), .B1(new_new_n68_), .B2(new_new_n85_), .ZN(ys__n81));
  OAI21_X1  g62(.A(new_new_n41_), .B1(new_new_n42_), .B2(new_new_n83_), .ZN(new_new_n87_));
  XOR2_X1   g63(.A(new_new_n44_), .B(new_new_n87_), .Z(new_new_n88_));
  OAI21_X1  g64(.A(new_new_n40_), .B1(new_new_n42_), .B2(new_new_n60_), .ZN(new_new_n89_));
  XOR2_X1   g65(.A(new_new_n44_), .B(new_new_n89_), .Z(new_new_n90_));
  OAI22_X1  g66(.A1(new_new_n69_), .A2(new_new_n88_), .B1(new_new_n68_), .B2(new_new_n90_), .ZN(ys__n90));
  OAI221_X1 g67(.A(new_new_n43_), .B1(new_new_n41_), .B2(new_new_n44_), .C1(new_new_n45_), .C2(new_new_n83_), .ZN(new_new_n92_));
  INV_X1    g68(.A(new_new_n92_), .ZN(new_new_n93_));
  XOR2_X1   g69(.A(new_new_n48_), .B(new_new_n92_), .Z(new_new_n94_));
  OAI21_X1  g70(.A(new_new_n62_), .B1(new_new_n45_), .B2(new_new_n60_), .ZN(new_new_n95_));
  INV_X1    g71(.A(new_new_n95_), .ZN(new_new_n96_));
  XOR2_X1   g72(.A(new_new_n48_), .B(new_new_n95_), .Z(new_new_n97_));
  OAI22_X1  g73(.A1(new_new_n69_), .A2(new_new_n94_), .B1(new_new_n68_), .B2(new_new_n97_), .ZN(ys__n100));
  OAI22_X1  g74(.A1(new_new_n30_), .A2(ys__n12), .B1(new_new_n48_), .B2(new_new_n93_), .ZN(new_new_n99_));
  XOR2_X1   g75(.A(new_new_n46_), .B(new_new_n99_), .Z(new_new_n100_));
  OAI21_X1  g76(.A(new_new_n47_), .B1(new_new_n48_), .B2(new_new_n96_), .ZN(new_new_n101_));
  XOR2_X1   g77(.A(new_new_n46_), .B(new_new_n101_), .Z(new_new_n102_));
  OAI22_X1  g78(.A1(new_new_n69_), .A2(new_new_n100_), .B1(new_new_n68_), .B2(new_new_n102_), .ZN(ys__n110));
  OR2_X1    g79(.A1(new_new_n36_), .A2(new_new_n56_), .ZN(ys__n111));
endmodule


