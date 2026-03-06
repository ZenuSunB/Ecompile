// Benchmark "netlist" written by ABC on Wed Sep 24 21:05:44 2025

module netlist ( 
    ys__n0, ys__n1, ys__n3, ys__n4, ys__n6, ys__n7, ys__n9, ys__n10,
    ys__n12, ys__n13, ys__n15, ys__n16, ys__n18, ys__n19, ys__n21, ys__n22,
    ys__n24, ys__n25, ys__n27, ys__n28, ys__n30, ys__n31, ys__n61, ys__n62,
    ys__n68, ys__n69, ys__n75, ys__n76, ys__n82, ys__n83, ys__n89, ys__n90,
    ys__n96, ys__n97, ys__n103, ys__n104, ys__n110, ys__n111, ys__n117,
    ys__n118, ys__n125, ys__n126, ys__n132, ys__n133, ys__n139, ys__n140,
    ys__n146, ys__n147, ys__n153, ys__n154, ys__n160, ys__n161, ys__n167,
    ys__n168, ys__n174, ys__n175, ys__n181, ys__n182, ys__n188, ys__n189,
    ys__n196, ys__n197, ys__n203, ys__n204,
    ys__n60, ys__n67, ys__n74, ys__n81, ys__n88, ys__n95, ys__n102,
    ys__n109, ys__n116, ys__n123, ys__n124, ys__n131, ys__n138, ys__n145,
    ys__n152, ys__n159, ys__n166, ys__n173, ys__n180, ys__n187, ys__n194,
    ys__n195, ys__n202, ys__n209, ys__n212, ys__n213, ys__n214, ys__n215,
    ys__n216, ys__n217, ys__n218, ys__n219, ys__n220  );
  input  ys__n0, ys__n1, ys__n3, ys__n4, ys__n6, ys__n7, ys__n9, ys__n10,
    ys__n12, ys__n13, ys__n15, ys__n16, ys__n18, ys__n19, ys__n21, ys__n22,
    ys__n24, ys__n25, ys__n27, ys__n28, ys__n30, ys__n31, ys__n61, ys__n62,
    ys__n68, ys__n69, ys__n75, ys__n76, ys__n82, ys__n83, ys__n89, ys__n90,
    ys__n96, ys__n97, ys__n103, ys__n104, ys__n110, ys__n111, ys__n117,
    ys__n118, ys__n125, ys__n126, ys__n132, ys__n133, ys__n139, ys__n140,
    ys__n146, ys__n147, ys__n153, ys__n154, ys__n160, ys__n161, ys__n167,
    ys__n168, ys__n174, ys__n175, ys__n181, ys__n182, ys__n188, ys__n189,
    ys__n196, ys__n197, ys__n203, ys__n204;
  output ys__n60, ys__n67, ys__n74, ys__n81, ys__n88, ys__n95, ys__n102,
    ys__n109, ys__n116, ys__n123, ys__n124, ys__n131, ys__n138, ys__n145,
    ys__n152, ys__n159, ys__n166, ys__n173, ys__n180, ys__n187, ys__n194,
    ys__n195, ys__n202, ys__n209, ys__n212, ys__n213, ys__n214, ys__n215,
    ys__n216, ys__n217, ys__n218, ys__n219, ys__n220;
  wire new_new_n98_, new_new_n99_, new_new_n100_, new_new_n101_,
    new_new_n102_, new_new_n103_, new_new_n104_, new_new_n105_,
    new_new_n106_, new_new_n107_, new_new_n108_, new_new_n109_,
    new_new_n110_, new_new_n111_, new_new_n112_, new_new_n113_,
    new_new_n114_, new_new_n115_, new_new_n116_, new_new_n117_,
    new_new_n118_, new_new_n119_, new_new_n120_, new_new_n121_,
    new_new_n122_, new_new_n123_, new_new_n124_, new_new_n125_,
    new_new_n126_, new_new_n127_, new_new_n128_, new_new_n129_,
    new_new_n130_, new_new_n131_, new_new_n132_, new_new_n133_,
    new_new_n134_, new_new_n135_, new_new_n136_, new_new_n137_,
    new_new_n138_, new_new_n139_, new_new_n140_, new_new_n141_,
    new_new_n142_, new_new_n143_, new_new_n144_, new_new_n145_,
    new_new_n146_, new_new_n147_, new_new_n148_, new_new_n149_,
    new_new_n150_, new_new_n151_, new_new_n152_, new_new_n153_,
    new_new_n154_, new_new_n155_, new_new_n156_, new_new_n157_,
    new_new_n158_, new_new_n159_, new_new_n160_, new_new_n161_,
    new_new_n162_, new_new_n163_, new_new_n164_, new_new_n165_,
    new_new_n166_, new_new_n167_, new_new_n168_, new_new_n169_,
    new_new_n170_, new_new_n171_, new_new_n172_, new_new_n173_,
    new_new_n174_, new_new_n175_, new_new_n176_, new_new_n177_,
    new_new_n178_, new_new_n179_, new_new_n180_, new_new_n181_,
    new_new_n182_, new_new_n183_, new_new_n184_, new_new_n185_,
    new_new_n186_, new_new_n187_, new_new_n188_, new_new_n189_,
    new_new_n190_, new_new_n191_, new_new_n193_, new_new_n194_,
    new_new_n195_, new_new_n197_, new_new_n198_, new_new_n199_,
    new_new_n201_, new_new_n202_, new_new_n203_, new_new_n205_,
    new_new_n206_, new_new_n207_, new_new_n209_, new_new_n210_,
    new_new_n211_, new_new_n213_, new_new_n214_, new_new_n215_,
    new_new_n217_, new_new_n218_, new_new_n219_, new_new_n221_,
    new_new_n222_, new_new_n223_, new_new_n225_, new_new_n226_,
    new_new_n227_, new_new_n230_, new_new_n231_, new_new_n232_,
    new_new_n234_, new_new_n235_, new_new_n236_, new_new_n238_,
    new_new_n239_, new_new_n240_, new_new_n242_, new_new_n243_,
    new_new_n244_, new_new_n246_, new_new_n247_, new_new_n248_,
    new_new_n250_, new_new_n251_, new_new_n252_, new_new_n254_,
    new_new_n255_, new_new_n256_, new_new_n258_, new_new_n259_,
    new_new_n260_, new_new_n262_, new_new_n263_, new_new_n264_,
    new_new_n266_, new_new_n267_, new_new_n268_, new_new_n271_,
    new_new_n272_, new_new_n273_, new_new_n275_, new_new_n276_,
    new_new_n277_;
  INV_X1    g000(.A(ys__n0), .ZN(new_new_n98_));
  INV_X1    g001(.A(ys__n1), .ZN(new_new_n99_));
  INV_X1    g002(.A(ys__n3), .ZN(new_new_n100_));
  INV_X1    g003(.A(ys__n4), .ZN(new_new_n101_));
  INV_X1    g004(.A(ys__n6), .ZN(new_new_n102_));
  INV_X1    g005(.A(ys__n7), .ZN(new_new_n103_));
  INV_X1    g006(.A(ys__n9), .ZN(new_new_n104_));
  INV_X1    g007(.A(ys__n10), .ZN(new_new_n105_));
  INV_X1    g008(.A(ys__n12), .ZN(new_new_n106_));
  INV_X1    g009(.A(ys__n13), .ZN(new_new_n107_));
  INV_X1    g010(.A(ys__n15), .ZN(new_new_n108_));
  INV_X1    g011(.A(ys__n16), .ZN(new_new_n109_));
  INV_X1    g012(.A(ys__n18), .ZN(new_new_n110_));
  INV_X1    g013(.A(ys__n19), .ZN(new_new_n111_));
  INV_X1    g014(.A(ys__n21), .ZN(new_new_n112_));
  INV_X1    g015(.A(ys__n22), .ZN(new_new_n113_));
  INV_X1    g016(.A(ys__n24), .ZN(new_new_n114_));
  INV_X1    g017(.A(ys__n25), .ZN(new_new_n115_));
  INV_X1    g018(.A(ys__n27), .ZN(new_new_n116_));
  INV_X1    g019(.A(ys__n28), .ZN(new_new_n117_));
  INV_X1    g020(.A(ys__n30), .ZN(new_new_n118_));
  INV_X1    g021(.A(ys__n31), .ZN(new_new_n119_));
  INV_X1    g022(.A(ys__n61), .ZN(new_new_n120_));
  INV_X1    g023(.A(ys__n62), .ZN(new_new_n121_));
  INV_X1    g024(.A(ys__n68), .ZN(new_new_n122_));
  INV_X1    g025(.A(ys__n69), .ZN(new_new_n123_));
  INV_X1    g026(.A(ys__n75), .ZN(new_new_n124_));
  INV_X1    g027(.A(ys__n76), .ZN(new_new_n125_));
  INV_X1    g028(.A(ys__n82), .ZN(new_new_n126_));
  INV_X1    g029(.A(ys__n83), .ZN(new_new_n127_));
  INV_X1    g030(.A(ys__n89), .ZN(new_new_n128_));
  INV_X1    g031(.A(ys__n90), .ZN(new_new_n129_));
  INV_X1    g032(.A(ys__n96), .ZN(new_new_n130_));
  INV_X1    g033(.A(ys__n97), .ZN(new_new_n131_));
  INV_X1    g034(.A(ys__n103), .ZN(new_new_n132_));
  INV_X1    g035(.A(ys__n104), .ZN(new_new_n133_));
  INV_X1    g036(.A(ys__n110), .ZN(new_new_n134_));
  INV_X1    g037(.A(ys__n111), .ZN(new_new_n135_));
  INV_X1    g038(.A(ys__n117), .ZN(new_new_n136_));
  INV_X1    g039(.A(ys__n118), .ZN(new_new_n137_));
  INV_X1    g040(.A(ys__n125), .ZN(new_new_n138_));
  INV_X1    g041(.A(ys__n126), .ZN(new_new_n139_));
  INV_X1    g042(.A(ys__n132), .ZN(new_new_n140_));
  INV_X1    g043(.A(ys__n133), .ZN(new_new_n141_));
  INV_X1    g044(.A(ys__n139), .ZN(new_new_n142_));
  INV_X1    g045(.A(ys__n140), .ZN(new_new_n143_));
  INV_X1    g046(.A(ys__n146), .ZN(new_new_n144_));
  INV_X1    g047(.A(ys__n147), .ZN(new_new_n145_));
  INV_X1    g048(.A(ys__n153), .ZN(new_new_n146_));
  INV_X1    g049(.A(ys__n154), .ZN(new_new_n147_));
  INV_X1    g050(.A(ys__n160), .ZN(new_new_n148_));
  INV_X1    g051(.A(ys__n161), .ZN(new_new_n149_));
  INV_X1    g052(.A(ys__n167), .ZN(new_new_n150_));
  INV_X1    g053(.A(ys__n168), .ZN(new_new_n151_));
  INV_X1    g054(.A(ys__n174), .ZN(new_new_n152_));
  INV_X1    g055(.A(ys__n175), .ZN(new_new_n153_));
  INV_X1    g056(.A(ys__n181), .ZN(new_new_n154_));
  INV_X1    g057(.A(ys__n182), .ZN(new_new_n155_));
  INV_X1    g058(.A(ys__n188), .ZN(new_new_n156_));
  INV_X1    g059(.A(ys__n189), .ZN(new_new_n157_));
  INV_X1    g060(.A(ys__n196), .ZN(new_new_n158_));
  INV_X1    g061(.A(ys__n197), .ZN(new_new_n159_));
  INV_X1    g062(.A(ys__n203), .ZN(new_new_n160_));
  INV_X1    g063(.A(ys__n204), .ZN(new_new_n161_));
  NOR2_X1   g064(.A1(new_new_n118_), .A2(new_new_n119_), .ZN(new_new_n162_));
  INV_X1    g065(.A(new_new_n162_), .ZN(new_new_n163_));
  OAI22_X1  g066(.A1(new_new_n116_), .A2(new_new_n117_), .B1(ys__n27), .B2(ys__n28), .ZN(new_new_n164_));
  OAI22_X1  g067(.A1(new_new_n116_), .A2(new_new_n117_), .B1(new_new_n163_), .B2(new_new_n164_), .ZN(new_new_n165_));
  INV_X1    g068(.A(new_new_n165_), .ZN(new_new_n166_));
  OAI22_X1  g069(.A1(new_new_n114_), .A2(new_new_n115_), .B1(ys__n24), .B2(ys__n25), .ZN(new_new_n167_));
  OAI22_X1  g070(.A1(new_new_n114_), .A2(new_new_n115_), .B1(new_new_n166_), .B2(new_new_n167_), .ZN(new_new_n168_));
  INV_X1    g071(.A(new_new_n168_), .ZN(new_new_n169_));
  OAI22_X1  g072(.A1(new_new_n112_), .A2(new_new_n113_), .B1(ys__n21), .B2(ys__n22), .ZN(new_new_n170_));
  OAI22_X1  g073(.A1(new_new_n112_), .A2(new_new_n113_), .B1(new_new_n169_), .B2(new_new_n170_), .ZN(new_new_n171_));
  INV_X1    g074(.A(new_new_n171_), .ZN(new_new_n172_));
  OAI22_X1  g075(.A1(new_new_n110_), .A2(new_new_n111_), .B1(ys__n18), .B2(ys__n19), .ZN(new_new_n173_));
  OAI22_X1  g076(.A1(new_new_n110_), .A2(new_new_n111_), .B1(new_new_n172_), .B2(new_new_n173_), .ZN(new_new_n174_));
  INV_X1    g077(.A(new_new_n174_), .ZN(new_new_n175_));
  OAI22_X1  g078(.A1(new_new_n108_), .A2(new_new_n109_), .B1(ys__n15), .B2(ys__n16), .ZN(new_new_n176_));
  OAI22_X1  g079(.A1(new_new_n108_), .A2(new_new_n109_), .B1(new_new_n175_), .B2(new_new_n176_), .ZN(new_new_n177_));
  INV_X1    g080(.A(new_new_n177_), .ZN(new_new_n178_));
  OAI22_X1  g081(.A1(new_new_n106_), .A2(new_new_n107_), .B1(ys__n12), .B2(ys__n13), .ZN(new_new_n179_));
  OAI22_X1  g082(.A1(new_new_n106_), .A2(new_new_n107_), .B1(new_new_n178_), .B2(new_new_n179_), .ZN(new_new_n180_));
  INV_X1    g083(.A(new_new_n180_), .ZN(new_new_n181_));
  OAI22_X1  g084(.A1(new_new_n104_), .A2(new_new_n105_), .B1(ys__n9), .B2(ys__n10), .ZN(new_new_n182_));
  OAI22_X1  g085(.A1(new_new_n104_), .A2(new_new_n105_), .B1(new_new_n181_), .B2(new_new_n182_), .ZN(new_new_n183_));
  INV_X1    g086(.A(new_new_n183_), .ZN(new_new_n184_));
  OAI22_X1  g087(.A1(new_new_n102_), .A2(new_new_n103_), .B1(ys__n6), .B2(ys__n7), .ZN(new_new_n185_));
  OAI22_X1  g088(.A1(new_new_n102_), .A2(new_new_n103_), .B1(new_new_n184_), .B2(new_new_n185_), .ZN(new_new_n186_));
  INV_X1    g089(.A(new_new_n186_), .ZN(new_new_n187_));
  OAI22_X1  g090(.A1(new_new_n100_), .A2(new_new_n101_), .B1(ys__n3), .B2(ys__n4), .ZN(new_new_n188_));
  OAI22_X1  g091(.A1(new_new_n100_), .A2(new_new_n101_), .B1(new_new_n187_), .B2(new_new_n188_), .ZN(new_new_n189_));
  INV_X1    g092(.A(new_new_n189_), .ZN(new_new_n190_));
  OAI22_X1  g093(.A1(ys__n0), .A2(ys__n1), .B1(new_new_n98_), .B2(new_new_n99_), .ZN(new_new_n191_));
  XNOR2_X1  g094(.A(new_new_n189_), .B(new_new_n191_), .ZN(ys__n60));
  OAI22_X1  g095(.A1(new_new_n98_), .A2(new_new_n99_), .B1(new_new_n190_), .B2(new_new_n191_), .ZN(new_new_n193_));
  INV_X1    g096(.A(new_new_n193_), .ZN(new_new_n194_));
  OAI22_X1  g097(.A1(ys__n61), .A2(ys__n62), .B1(new_new_n120_), .B2(new_new_n121_), .ZN(new_new_n195_));
  XNOR2_X1  g098(.A(new_new_n193_), .B(new_new_n195_), .ZN(ys__n67));
  OAI22_X1  g099(.A1(new_new_n120_), .A2(new_new_n121_), .B1(new_new_n194_), .B2(new_new_n195_), .ZN(new_new_n197_));
  INV_X1    g100(.A(new_new_n197_), .ZN(new_new_n198_));
  OAI22_X1  g101(.A1(ys__n68), .A2(ys__n69), .B1(new_new_n122_), .B2(new_new_n123_), .ZN(new_new_n199_));
  XNOR2_X1  g102(.A(new_new_n197_), .B(new_new_n199_), .ZN(ys__n74));
  OAI22_X1  g103(.A1(new_new_n122_), .A2(new_new_n123_), .B1(new_new_n198_), .B2(new_new_n199_), .ZN(new_new_n201_));
  INV_X1    g104(.A(new_new_n201_), .ZN(new_new_n202_));
  OAI22_X1  g105(.A1(ys__n75), .A2(ys__n76), .B1(new_new_n124_), .B2(new_new_n125_), .ZN(new_new_n203_));
  XNOR2_X1  g106(.A(new_new_n201_), .B(new_new_n203_), .ZN(ys__n81));
  OAI22_X1  g107(.A1(new_new_n124_), .A2(new_new_n125_), .B1(new_new_n202_), .B2(new_new_n203_), .ZN(new_new_n205_));
  INV_X1    g108(.A(new_new_n205_), .ZN(new_new_n206_));
  OAI22_X1  g109(.A1(ys__n82), .A2(ys__n83), .B1(new_new_n126_), .B2(new_new_n127_), .ZN(new_new_n207_));
  XNOR2_X1  g110(.A(new_new_n205_), .B(new_new_n207_), .ZN(ys__n88));
  OAI22_X1  g111(.A1(new_new_n126_), .A2(new_new_n127_), .B1(new_new_n206_), .B2(new_new_n207_), .ZN(new_new_n209_));
  INV_X1    g112(.A(new_new_n209_), .ZN(new_new_n210_));
  OAI22_X1  g113(.A1(ys__n89), .A2(ys__n90), .B1(new_new_n128_), .B2(new_new_n129_), .ZN(new_new_n211_));
  XNOR2_X1  g114(.A(new_new_n209_), .B(new_new_n211_), .ZN(ys__n95));
  OAI22_X1  g115(.A1(new_new_n128_), .A2(new_new_n129_), .B1(new_new_n210_), .B2(new_new_n211_), .ZN(new_new_n213_));
  INV_X1    g116(.A(new_new_n213_), .ZN(new_new_n214_));
  OAI22_X1  g117(.A1(ys__n96), .A2(ys__n97), .B1(new_new_n130_), .B2(new_new_n131_), .ZN(new_new_n215_));
  XNOR2_X1  g118(.A(new_new_n213_), .B(new_new_n215_), .ZN(ys__n102));
  OAI22_X1  g119(.A1(new_new_n130_), .A2(new_new_n131_), .B1(new_new_n214_), .B2(new_new_n215_), .ZN(new_new_n217_));
  INV_X1    g120(.A(new_new_n217_), .ZN(new_new_n218_));
  OAI22_X1  g121(.A1(ys__n103), .A2(ys__n104), .B1(new_new_n132_), .B2(new_new_n133_), .ZN(new_new_n219_));
  XNOR2_X1  g122(.A(new_new_n217_), .B(new_new_n219_), .ZN(ys__n109));
  OAI22_X1  g123(.A1(new_new_n132_), .A2(new_new_n133_), .B1(new_new_n218_), .B2(new_new_n219_), .ZN(new_new_n221_));
  INV_X1    g124(.A(new_new_n221_), .ZN(new_new_n222_));
  OAI22_X1  g125(.A1(ys__n110), .A2(ys__n111), .B1(new_new_n134_), .B2(new_new_n135_), .ZN(new_new_n223_));
  XNOR2_X1  g126(.A(new_new_n221_), .B(new_new_n223_), .ZN(ys__n116));
  OAI22_X1  g127(.A1(new_new_n134_), .A2(new_new_n135_), .B1(new_new_n222_), .B2(new_new_n223_), .ZN(new_new_n225_));
  INV_X1    g128(.A(new_new_n225_), .ZN(new_new_n226_));
  OAI22_X1  g129(.A1(ys__n117), .A2(ys__n118), .B1(new_new_n136_), .B2(new_new_n137_), .ZN(new_new_n227_));
  XNOR2_X1  g130(.A(new_new_n225_), .B(new_new_n227_), .ZN(ys__n123));
  XNOR2_X1  g131(.A(new_new_n162_), .B(new_new_n164_), .ZN(ys__n124));
  OAI22_X1  g132(.A1(new_new_n136_), .A2(new_new_n137_), .B1(new_new_n226_), .B2(new_new_n227_), .ZN(new_new_n230_));
  INV_X1    g133(.A(new_new_n230_), .ZN(new_new_n231_));
  OAI22_X1  g134(.A1(ys__n125), .A2(ys__n126), .B1(new_new_n138_), .B2(new_new_n139_), .ZN(new_new_n232_));
  XNOR2_X1  g135(.A(new_new_n230_), .B(new_new_n232_), .ZN(ys__n131));
  OAI22_X1  g136(.A1(new_new_n138_), .A2(new_new_n139_), .B1(new_new_n231_), .B2(new_new_n232_), .ZN(new_new_n234_));
  INV_X1    g137(.A(new_new_n234_), .ZN(new_new_n235_));
  OAI22_X1  g138(.A1(ys__n132), .A2(ys__n133), .B1(new_new_n140_), .B2(new_new_n141_), .ZN(new_new_n236_));
  XNOR2_X1  g139(.A(new_new_n234_), .B(new_new_n236_), .ZN(ys__n138));
  OAI22_X1  g140(.A1(new_new_n140_), .A2(new_new_n141_), .B1(new_new_n235_), .B2(new_new_n236_), .ZN(new_new_n238_));
  INV_X1    g141(.A(new_new_n238_), .ZN(new_new_n239_));
  OAI22_X1  g142(.A1(ys__n139), .A2(ys__n140), .B1(new_new_n142_), .B2(new_new_n143_), .ZN(new_new_n240_));
  XNOR2_X1  g143(.A(new_new_n238_), .B(new_new_n240_), .ZN(ys__n145));
  OAI22_X1  g144(.A1(new_new_n142_), .A2(new_new_n143_), .B1(new_new_n239_), .B2(new_new_n240_), .ZN(new_new_n242_));
  INV_X1    g145(.A(new_new_n242_), .ZN(new_new_n243_));
  OAI22_X1  g146(.A1(ys__n146), .A2(ys__n147), .B1(new_new_n144_), .B2(new_new_n145_), .ZN(new_new_n244_));
  XNOR2_X1  g147(.A(new_new_n242_), .B(new_new_n244_), .ZN(ys__n152));
  OAI22_X1  g148(.A1(new_new_n144_), .A2(new_new_n145_), .B1(new_new_n243_), .B2(new_new_n244_), .ZN(new_new_n246_));
  INV_X1    g149(.A(new_new_n246_), .ZN(new_new_n247_));
  OAI22_X1  g150(.A1(ys__n153), .A2(ys__n154), .B1(new_new_n146_), .B2(new_new_n147_), .ZN(new_new_n248_));
  XNOR2_X1  g151(.A(new_new_n246_), .B(new_new_n248_), .ZN(ys__n159));
  OAI22_X1  g152(.A1(new_new_n146_), .A2(new_new_n147_), .B1(new_new_n247_), .B2(new_new_n248_), .ZN(new_new_n250_));
  INV_X1    g153(.A(new_new_n250_), .ZN(new_new_n251_));
  OAI22_X1  g154(.A1(ys__n160), .A2(ys__n161), .B1(new_new_n148_), .B2(new_new_n149_), .ZN(new_new_n252_));
  XNOR2_X1  g155(.A(new_new_n250_), .B(new_new_n252_), .ZN(ys__n166));
  OAI22_X1  g156(.A1(new_new_n148_), .A2(new_new_n149_), .B1(new_new_n251_), .B2(new_new_n252_), .ZN(new_new_n254_));
  INV_X1    g157(.A(new_new_n254_), .ZN(new_new_n255_));
  OAI22_X1  g158(.A1(ys__n167), .A2(ys__n168), .B1(new_new_n150_), .B2(new_new_n151_), .ZN(new_new_n256_));
  XNOR2_X1  g159(.A(new_new_n254_), .B(new_new_n256_), .ZN(ys__n173));
  OAI22_X1  g160(.A1(new_new_n150_), .A2(new_new_n151_), .B1(new_new_n255_), .B2(new_new_n256_), .ZN(new_new_n258_));
  INV_X1    g161(.A(new_new_n258_), .ZN(new_new_n259_));
  OAI22_X1  g162(.A1(ys__n174), .A2(ys__n175), .B1(new_new_n152_), .B2(new_new_n153_), .ZN(new_new_n260_));
  XNOR2_X1  g163(.A(new_new_n258_), .B(new_new_n260_), .ZN(ys__n180));
  OAI22_X1  g164(.A1(new_new_n152_), .A2(new_new_n153_), .B1(new_new_n259_), .B2(new_new_n260_), .ZN(new_new_n262_));
  INV_X1    g165(.A(new_new_n262_), .ZN(new_new_n263_));
  OAI22_X1  g166(.A1(ys__n181), .A2(ys__n182), .B1(new_new_n154_), .B2(new_new_n155_), .ZN(new_new_n264_));
  XNOR2_X1  g167(.A(new_new_n262_), .B(new_new_n264_), .ZN(ys__n187));
  OAI22_X1  g168(.A1(new_new_n154_), .A2(new_new_n155_), .B1(new_new_n263_), .B2(new_new_n264_), .ZN(new_new_n266_));
  INV_X1    g169(.A(new_new_n266_), .ZN(new_new_n267_));
  OAI22_X1  g170(.A1(ys__n188), .A2(ys__n189), .B1(new_new_n156_), .B2(new_new_n157_), .ZN(new_new_n268_));
  XNOR2_X1  g171(.A(new_new_n266_), .B(new_new_n268_), .ZN(ys__n194));
  XNOR2_X1  g172(.A(new_new_n165_), .B(new_new_n167_), .ZN(ys__n195));
  OAI22_X1  g173(.A1(new_new_n156_), .A2(new_new_n157_), .B1(new_new_n267_), .B2(new_new_n268_), .ZN(new_new_n271_));
  INV_X1    g174(.A(new_new_n271_), .ZN(new_new_n272_));
  OAI22_X1  g175(.A1(ys__n196), .A2(ys__n197), .B1(new_new_n158_), .B2(new_new_n159_), .ZN(new_new_n273_));
  XNOR2_X1  g176(.A(new_new_n271_), .B(new_new_n273_), .ZN(ys__n202));
  OAI22_X1  g177(.A1(new_new_n158_), .A2(new_new_n159_), .B1(new_new_n272_), .B2(new_new_n273_), .ZN(new_new_n275_));
  INV_X1    g178(.A(new_new_n275_), .ZN(new_new_n276_));
  OAI22_X1  g179(.A1(ys__n203), .A2(ys__n204), .B1(new_new_n160_), .B2(new_new_n161_), .ZN(new_new_n277_));
  XNOR2_X1  g180(.A(new_new_n275_), .B(new_new_n277_), .ZN(ys__n209));
  OAI22_X1  g181(.A1(new_new_n160_), .A2(new_new_n161_), .B1(new_new_n276_), .B2(new_new_n277_), .ZN(ys__n212));
  XNOR2_X1  g182(.A(new_new_n168_), .B(new_new_n170_), .ZN(ys__n213));
  XNOR2_X1  g183(.A(new_new_n171_), .B(new_new_n173_), .ZN(ys__n214));
  XNOR2_X1  g184(.A(new_new_n174_), .B(new_new_n176_), .ZN(ys__n215));
  XNOR2_X1  g185(.A(new_new_n177_), .B(new_new_n179_), .ZN(ys__n216));
  XNOR2_X1  g186(.A(new_new_n180_), .B(new_new_n182_), .ZN(ys__n217));
  XNOR2_X1  g187(.A(new_new_n183_), .B(new_new_n185_), .ZN(ys__n218));
  XNOR2_X1  g188(.A(new_new_n186_), .B(new_new_n188_), .ZN(ys__n219));
  OAI22_X1  g189(.A1(new_new_n118_), .A2(ys__n31), .B1(ys__n30), .B2(new_new_n119_), .ZN(ys__n220));
endmodule


