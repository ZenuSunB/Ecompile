// Benchmark "/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS85/c17" written by ABC on Thu Mar 26 14:11:41 2026

module \/data1/home/sunbin/workspace/E-Graph-Syn/Ecompile/converted_circuit_strash/ISCAS85/c17  ( 
    pi0, pi1, pi2, pi3, pi4,
    po0, po1  );
  input  pi0, pi1, pi2, pi3, pi4;
  output po0, po1;
  wire new_n8_, new_n9_, new_n11_;
  INVx1_ASAP7_75t_R         g0(.A(pi1), .Y(new_n8_));
  NAND2xp33_ASAP7_75t_R     g1(.A(pi0), .B(pi2), .Y(new_n9_));
  A2O1A1Ixp33_ASAP7_75t_R   g2(.A1(pi2), .A2(pi3), .B(new_n8_), .C(new_n9_), .Y(po0));
  INVx1_ASAP7_75t_R         g3(.A(pi4), .Y(new_n11_));
  AOI22xp33_ASAP7_75t_R     g4(.A1(pi2), .A2(pi3), .B1(new_n8_), .B2(new_n11_), .Y(po1));
endmodule


